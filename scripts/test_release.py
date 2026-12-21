import hashlib
import json
import unittest
from contextlib import redirect_stdout
from io import StringIO
from tempfile import TemporaryDirectory
from pathlib import Path

from check_release import audit, decode, check_runs


def fixture():
    rows = []
    for i, level in enumerate([8, 1, 8, 32, 8, 32, 1, 32, 1, 8]):
        report = json.loads(Path(f"results/47/load-{level}.json").read_text())
        rows.append(dict(index=i, exit=0, wall_seconds=100, counts=[128] * 6, report=report))
    return rows


class ReaderTests(unittest.TestCase):
    def setUp(self):
        path = Path("results/49/load.jsonl")
        self.header, *self.rows = map(decode, path.read_text().splitlines())

    def read_export(self):
        with TemporaryDirectory() as folder, redirect_stdout(StringIO()):
            path = Path(folder) / "load.jsonl"
            path.write_text("\n".join(map(json.dumps, [self.header, *self.rows])))
            audit(path)

    def elapsed(self, index, seconds):
        self.rows[index]["report"].update(elapsed_seconds=seconds,
                                          goodput_units_per_second=128 / seconds)

    def test_short_warmup(self):
        self.elapsed(0, 0.001)
        with self.assertRaisesRegex(ValueError, "longest hold"):
            self.read_export()

    def test_outlying_maximum_preserves_percentiles(self):
        samples = self.rows[3]["report"]["hold_latency_us"]
        samples[samples.index(max(samples))] = 1_000_000_000
        with self.assertRaisesRegex(ValueError, "longest hold"):
            self.read_export()

    def test_impossible_total(self):
        samples = self.rows[1]["report"]["hold_latency_us"]
        self.elapsed(1, (max(samples) + 1) / 1_000_000)
        with self.assertRaisesRegex(ValueError, "total hold"):
            self.read_export()

    def test_duration_boundaries(self):
        for index in (1, 2, 3):
            report = self.rows[index]["report"]
            samples = report["hold_latency_us"]
            limit = max(max(samples), sum(samples) / report["concurrency"])
            self.elapsed(index, limit / 1_000_000)
        eight = self.rows[2]["report"]["elapsed_seconds"]
        self.header["utc"] = "2024-02-29T00:00:00Z"
        self.read_export()
        self.elapsed(2, eight - 0.000001)
        with self.assertRaises(ValueError):
            self.read_export()

    def test_machine(self):
        for value in (None, "", "  ", 5, float("inf"), float("-inf")):
            for row in self.rows:
                row["report"]["machine"] = value
            with self.subTest(value=value), self.assertRaises(ValueError):
                self.read_export()

    def test_timestamp(self):
        for value in ("bad", "2026-02-29T01:02:03Z", "2026-01-01T00:00:00",
                      "2026-01-01T00:00:00-05:00", "2026-01-01 00:00:00Z"):
            self.header["utc"] = value
            with self.subTest(value=value), self.assertRaises(ValueError):
                self.read_export()

    def test_nonstandard_constants(self):
        for value in (float("nan"), float("inf"), float("-inf")):
            self.header["smoke"]["startup_seconds"] = value
            with self.subTest(value=value), self.assertRaisesRegex(ValueError, "JSON constant"):
                self.read_export()

    def test_smoke_fields(self):
        for key, value in (("failure", "lost"), ("unknown", 0)):
            self.header["smoke"][key] = value
            with self.subTest(key=key), self.assertRaises(ValueError):
                self.read_export()
            del self.header["smoke"][key]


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
