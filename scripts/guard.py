#!/usr/bin/env python3
"""Factory guard: deterministic checks that an agent cannot satisfy by weakening tests.

Usage:
  python scripts/guard.py docs                 # AGENTS.md budget and referenced paths
  python scripts/guard.py diff [--base REF]    # protected paths, test weakening, test count

`diff` compares the merge-base of REF (default: env GUARD_BASE or "main") with the
working tree, so it covers committed and uncommitted changes.
Set GUARD_ALLOW_PROTECTED=1 only when a human has approved a protected change
(CI sets it from the `protected-change` PR label).
Standard library only. Exit code 1 on any violation.
"""

from __future__ import annotations

import fnmatch
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PROTECTED_LIST = ROOT / "scripts" / "protected-paths.txt"
AGENTS_MAX_LINES = 150

TEST_FILE_PATTERNS = [
    "acceptance/*",
    "tests/*",
    "test/*",
    "*/tests/*",
    "*/test/*",
    "test_*.py",
    "*_test.py",
    "*_test.go",
    "*.test.ts",
    "*.test.tsx",
    "*.test.js",
    "*.spec.ts",
    "*.spec.js",
    "tb/*",
    "*/tb/*",
]
# Markers that disable or skip tests, added in test files.
SKIP_MARKERS = re.compile(
    r"@pytest\.mark\.(skip|xfail)|pytest\.skip\(|@unittest\.skip|"
    r"\b(it|test|describe)\.(skip|only|todo)\(|\bx(it|describe|test)\(|"
    r"#\[ignore\]|\bt\.Skip(Now|f)?\(",
)
# Suppressions, added anywhere.
SUPPRESSION_MARKERS = re.compile(
    r"#\s*type:\s*ignore|#\s*noqa|#\s*pragma:\s*no\s*cover|@ts-ignore|@ts-expect-error|"
    r"eslint-disable|#\[allow\(|//\s*NOLINT|//\s*nolint|verilator\s+lint_off",
)
TEST_DEFINITIONS = {
    ".py": re.compile(r"^\s*(async\s+)?def\s+test_\w*\s*\(", re.M),
    ".rs": re.compile(r"#\[(tokio::)?test\]"),
    ".go": re.compile(r"^func\s+Test\w*\(", re.M),
    ".ts": re.compile(r"\b(it|test)\(\s*['\"`]"),
    ".tsx": re.compile(r"\b(it|test)\(\s*['\"`]"),
    ".js": re.compile(r"\b(it|test)\(\s*['\"`]"),
}


def git(*args: str) -> str:
    return subprocess.run(
        ["git", *args], cwd=ROOT, check=True, capture_output=True, text=True
    ).stdout


def protected_patterns() -> list[str]:
    lines = PROTECTED_LIST.read_text(encoding="utf-8").splitlines()
    return [ln.strip() for ln in lines if ln.strip() and not ln.strip().startswith("#")]


def is_protected(path: str, patterns: list[str]) -> bool:
    for p in patterns:
        if p.endswith("/**"):
            if path.startswith(p[:-3] + "/") or path == p[:-3]:
                return True
        elif fnmatch.fnmatch(path, p):
            return True
    return False


def is_test_file(path: str) -> bool:
    return any(fnmatch.fnmatch(path, p) for p in TEST_FILE_PATTERNS)


def count_tests(text: str, suffix: str) -> int:
    rx = TEST_DEFINITIONS.get(suffix)
    return len(rx.findall(text)) if rx else 0


def check_docs() -> list[str]:
    problems: list[str] = []
    agents = ROOT / "AGENTS.md"
    if not agents.exists():
        return ["AGENTS.md is missing"]
    text = agents.read_text(encoding="utf-8")
    n = len(text.splitlines())
    if n > AGENTS_MAX_LINES:
        problems.append(f"AGENTS.md has {n} lines (budget {AGENTS_MAX_LINES}); prune it")
    for ref in sorted(
        set(re.findall(r"`((?:[\w.-]+/)*[\w.-]+\.(?:md|py|txt|toml|yml|yaml|json|sh))`", text))
    ):
        if not (ROOT / ref).exists():
            problems.append(f"AGENTS.md references `{ref}`, which does not exist")
    claude = ROOT / "CLAUDE.md"
    if claude.exists() and "@AGENTS.md" not in claude.read_text(encoding="utf-8"):
        problems.append("CLAUDE.md does not import @AGENTS.md")
    return problems


def check_diff(base: str) -> list[str]:
    problems: list[str] = []
    merge_base = git("merge-base", base, "HEAD").strip()
    changed = [ln.split("\t") for ln in git("diff", "--name-status", merge_base).splitlines() if ln]
    untracked = git("ls-files", "--others", "--exclude-standard").splitlines()
    entries = [
        (parts[0][0], parts[-1], parts[1] if parts[0].startswith("R") else parts[-1])
        for parts in changed
    ]
    entries += [("A", p, p) for p in untracked]

    patterns = protected_patterns()
    allow = os.environ.get("GUARD_ALLOW_PROTECTED") == "1"
    for status, path, old in entries:
        for p in {path, old}:
            if is_protected(p, patterns):
                msg = f"protected path changed ({status}): {p}"
                if allow:
                    print(f"guard: allowed by protected-change approval: {msg}")
                else:
                    problems.append(msg + "  (needs human approval: `protected-change` label)")

    diff = git("diff", "-U0", merge_base)
    for p in untracked:
        try:
            body = (ROOT / p).read_text(encoding="utf-8")
        except (UnicodeDecodeError, OSError):
            continue
        diff += f"\n+++ b/{p}\n" + "".join(f"+{ln}\n" for ln in body.splitlines())
    current = None
    for line in diff.splitlines():
        if line.startswith("+++ "):
            current = line[6:] if line.startswith("+++ b/") else None
            continue
        if not current or not line.startswith("+") or line.startswith("+++"):
            continue
        added = line[1:]
        if is_test_file(current) and SKIP_MARKERS.search(added):
            problems.append(f"test disabled/skipped in {current}: {added.strip()[:100]}")
        if SUPPRESSION_MARKERS.search(added) and current != "scripts/guard.py":
            problems.append(f"suppression added in {current}: {added.strip()[:100]}")

    for status, path, old in entries:
        suffix = Path(path).suffix
        if suffix not in TEST_DEFINITIONS or not is_test_file(old):
            continue
        try:
            before = git("show", f"{merge_base}:{old}") if status != "A" else ""
        except subprocess.CalledProcessError:
            before = ""
        after_path = ROOT / path
        after = after_path.read_text(encoding="utf-8") if after_path.exists() else ""
        b, a = count_tests(before, suffix), count_tests(after, suffix)
        if a < b:
            problems.append(f"test count fell in {path}: {b} -> {a}")
    return problems


def main(argv: list[str]) -> int:
    if not argv or argv[0] not in {"docs", "diff"}:
        print(__doc__)
        return 2
    if argv[0] == "docs":
        problems = check_docs()
    else:
        base = os.environ.get("GUARD_BASE", "main")
        if "--base" in argv:
            base = argv[argv.index("--base") + 1]
        problems = check_diff(base)
    for p in problems:
        print(f"guard {argv[0]}: FAIL {p}")
    if not problems:
        print(f"guard {argv[0]}: ok")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
