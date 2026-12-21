import argparse
import hashlib
import json
import platform
import subprocess
from datetime import datetime, timezone
from pathlib import Path
from time import perf_counter

from check_release import audit, decode
from disposable import cluster, local_environment
from recovery import smoke

TARGET = Path("target/dq49").resolve()
SERVICE = TARGET / "release/dropqueue.exe"
HARNESS = TARGET / "release/dropqueue-harness.exe"


def output(*args):
    return subprocess.check_output(args, text=True).strip()


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def build():
    if output("git", "status", "--porcelain"):
        raise RuntimeError("use a clean checkout")
    revision = output("git", "rev-parse", "HEAD")
    subprocess.run(["cargo", "build", "--release", "--locked", "--bins", "--jobs", "2",
                    "--target-dir", TARGET], check=True)
    return dict(commit=revision, profile="release", service=digest(SERVICE),
                harness=digest(HARNESS), lock=digest(Path("Cargo.lock")),
                rust=output("rustc", "--version"), cargo=output("cargo", "--version"),
                system=platform.platform(), python=platform.python_version())


def observe(db, index, level):
    path = db.directory / f"{index}.json"
    command = [HARNESS, "load", "--customers", "128", "--units", "128",
               "--concurrency", str(level), "--service-bin", SERVICE,
               "--database-url", db.url, "--report", path]
    env = local_environment()
    start = perf_counter()
    with subprocess.Popen(command, env=env, stderr=subprocess.DEVNULL) as process:
        status = process.wait()
    row = dict(index=index, exit=status, wall_seconds=perf_counter() - start,
               report=None, counts=None)
    try:
        row["report"] = decode(path.read_text())
        row["counts"] = db.counts(f"dq_load_{process.pid}")
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        row["failure"] = type(error).__name__
    return row


def campaign(db, header, path):
    with path.open("x", encoding="utf-8") as log:
        print(json.dumps(header), file=log, flush=True)
        for index, level in enumerate([8, 1, 8, 32, 8, 32, 1, 32, 1, 8]):
            row = observe(db, index, level)
            print(json.dumps(row, separators=(",", ":")), file=log, flush=True)
            print(f"Run {index}, concurrency {level}, exit {row['exit']}", flush=True)
    audit(path)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--measure", type=Path, metavar="NEW_JSONL")
    args = parser.parse_args()
    header = build()
    with cluster() as db:
        header.update(postgres=db.sql("show server_version"), settings=db.settings,
                      utc=datetime.now(timezone.utc).isoformat(), smoke=smoke(db, SERVICE))
        if args.measure:
            campaign(db, header, args.measure)


if __name__ == "__main__":
    main()
