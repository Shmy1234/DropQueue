import hashlib
import json
import unittest
from tempfile import TemporaryDirectory
from pathlib import Path

from check_release import audit, decode, check_runs


def fixture():
    rows = []
    for i, level in enumerate([8, 1, 8, 32, 8, 32, 1, 32, 1, 8]):
        report = json.loads(Path(f"results/47/load-{level}.json").read_text())
        rows.append(dict(index=i, exit=0, wall_seconds=100, counts=[128] * 6, report=report))
    return rows


class EvidenceTests(unittest.TestCase):
    def setUp(self):
        self.rows = fixture()
        self.commit = self.rows[0]["report"]["git_commit"]

    def test_warmup_excluded_and_rounds_balanced(self):
        groups = check_runs(self.rows, self.commit)
        self.assertEqual({k: len(v) for k, v in groups.items()}, {1: 3, 8: 3, 32: 3})

    def test_incomplete_reordered_or_failed(self):
        for rows in (self.rows[:-1], self.rows + self.rows[:1], self.rows[::-1]):
            with self.assertRaises(ValueError):
                check_runs(rows, self.commit)
        for key, value in (("exit", 1), ("counts", [128] * 5 + [127]), ("wall_seconds", 0)):
            rows = fixture()
            rows[0][key] = value
            with self.assertRaises(ValueError):
                check_runs(rows, self.commit)

    def test_invalid_exports(self):
        for key, value in (
            ("errors", False), ("errors", 1), ("confirmed_units", 127),
            ("elapsed_seconds", float("inf")), ("goodput_units_per_second", 2),
            ("violations", {}), ("hold_latency_us", [1] * 127),
            ("hold_latency_us", [True] * 128), ("git_commit", "other"),
            ("units", 127), ("parameters", {}), ("concurrency", 32),
        ):
            rows = fixture()
            rows[1]["report"][key] = value
            with self.subTest(key=key), self.assertRaises(ValueError):
                check_runs(rows, self.commit)

    def test_changed_percentile_or_counter(self):
        for key in ("p50", "p95", "p99", "oversell", "unknown", "lost_confirmation"):
            rows = fixture()
            report = rows[-1]["report"]
            target = report["latency_ms"]["hold"] if key.startswith("p") else report["violations"]
            target[key] = 1
            with self.assertRaises(ValueError):
                check_runs(rows, self.commit)

    def test_artifact_requires_successful_restart(self):
        header = dict(commit=self.commit, profile="release", settings="127.0.0.1|on|on|on",
                      service="1"*64, harness="2"*64, lock="3"*64,
                      smoke=dict(counts=[1]*5+[0], startup_seconds=1, restart_seconds=2))
        with TemporaryDirectory() as folder:
            path = Path(folder) / "load.jsonl"
            path.write_text("\n".join(map(json.dumps, [header, *self.rows])))
            with self.assertRaisesRegex(ValueError, "smoke inventory"):
                audit(path)

    def test_published_metrics_match_raw_observations(self):
        folder = Path("results/49")
        header, warmup, *rows = map(decode, (folder / "load.jsonl").read_text().splitlines())
        self.assertEqual(header["commit"], "f84a2ccbca34d9c885434def6338a6145f7e94ba")
        self.assertEqual(header["lock"], hashlib.sha256(Path("Cargo.lock").read_bytes()).hexdigest())
        check_runs([warmup, *rows], header["commit"])
        summary = (folder / "README.md").read_text(encoding="utf-8").splitlines()
        for level in (1, 8, 32):
            runs = []
            for row in rows:
                report = row["report"]
                if report["concurrency"] == level:
                    samples = sorted(report["hold_latency_us"])
                    values = [samples[i] / 1000 for i in (63, 121, 126)]
                    runs.append([*values, report["confirmed_units"] / report["elapsed_seconds"]])
            cells = [str(level)]
            for column in zip(*runs):
                low, middle, high = sorted(column)
                cells.append(f"{middle:.3f} ({low:.3f}-{high:.3f})")
            self.assertIn("| " + " | ".join(cells) + " |", summary)

    def test_duplicate_keys(self):
        with self.assertRaises(ValueError):
            decode('{"violations":{"oversell":1,"oversell":0}}')


if __name__ == "__main__":
    unittest.main()
