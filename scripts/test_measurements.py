import csv
import json
import math
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from fault_summary import OUTPUT, VIOLATIONS, counters, unique_fields

LOAD_VIOLATIONS = {"oversell", "double_confirmation", "idempotency_mismatch", "lost_confirmation"}
SEED_COLUMNS = (
    "seed status planned_units planned_kills delayed_webhooks duplicate_deliveries kills "
    "late_webhooks replay_restarts double_confirmation idempotency_mismatch inventory_mismatch "
    "lost_confirmation oversell unexpected_confirmation webhook_mismatch recovery_p50_ms "
    "recovery_p95_ms violations events reservations confirmations claimed confirmed_units inventory held"
).split()


def read_load(path):
    report = json.loads(path.read_text(), object_pairs_hook=unique_fields)
    violations = report.get("violations")
    if not counters(violations, LOAD_VIOLATIONS) or any(violations.values()):
        raise ValueError("expected four zero load violation counters")
    return report


def read_seeds(path):
    with path.open(newline="") as stream:
        reader = csv.reader(stream, strict=True)
        if next(reader, None) != SEED_COLUMNS:
            raise ValueError("unexpected seed columns")
        rows = [dict(zip(SEED_COLUMNS, row, strict=True)) for row in reader]
    if len(rows) != 200:
        raise ValueError("expected 200 seed rows")
    return rows


class InvalidMeasurements(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name) / "report"

    def reject_csv(self, rows):
        with self.path.open("w", newline="") as stream:
            csv.writer(stream).writerows(rows)
        with self.assertRaises(ValueError):
            read_seeds(self.path)

    def test_hidden_violations(self):
        for field in ("oversell", "inventory_mismatch"):
            with self.subTest(field=field):
                with (OUTPUT / "faults.csv").open(newline="") as stream:
                    header, *rows = csv.reader(stream)
                rows[0][header.index(field)] = "1"
                self.reject_csv([header + [field]] + [row + ["0"] for row in rows])

    def test_csv_shape(self):
        with (OUTPUT / "faults.csv").open(newline="") as stream:
            rows = list(csv.reader(stream))
        cases = {
            "missing column": [row[:-1] for row in rows],
            "unknown column": [row + ["unknown"] for row in rows],
            "missing row": rows[:-1],
            "extra row": rows + [rows[-1]],
            "short row": rows[:-1] + [rows[-1][:-1]],
            "extra cell": rows[:-1] + [rows[-1] + ["0"]],
        }
        for name, data in cases.items():
            with self.subTest(case=name):
                self.reject_csv(data)

    def test_load_violations(self):
        report = json.loads((OUTPUT / "load-1.json").read_text())
        valid = report.pop("violations")
        missing = valid.copy()
        del missing["oversell"]
        cases = [report, dict(report, violations=None), dict(report, violations=missing),
                 dict(report, violations=dict(valid, unknown=0))]
        cases.extend(dict(report, violations=dict(valid, oversell=value))
                     for value in (1, False, 0.0, -1, "0"))
        for data in cases:
            with self.subTest(violations=data.get("violations"), present="violations" in data):
                self.path.write_text(json.dumps(data))
                with self.assertRaises(ValueError):
                    read_load(self.path)

    def test_duplicate_json_fields(self):
        source = (OUTPUT / "load-1.json").read_text()
        for key, value in (("violations", "{}"), ("oversell", "1")):
            with self.subTest(key=key):
                token = f'"{key}":'
                self.path.write_text(source.replace(token, f"{token} {value}, {token}"))
                with self.assertRaisesRegex(ValueError, "duplicate report field"):
                    read_load(self.path)


class Measurements(unittest.TestCase):
    def test_debug_hold_samples_reproduce_every_percentile(self):
        for concurrency in (1, 8, 32):
            with self.subTest(concurrency=concurrency):
                path = OUTPUT / f"load-{concurrency}.json"
                report = read_load(path)
                self.assertEqual(report["concurrency"], concurrency)
                samples = sorted(report["hold_latency_us"])
                self.assertTrue(all(type(n) is int and n >= 0 for n in samples))
                self.assertEqual(len(samples), 128)
                self.assertEqual(report["confirmed_units"], len(samples))
                self.assertEqual(report["errors"], 0)
                self.assertEqual(report["goodput_units_per_second"],
                                 len(samples) / report["elapsed_seconds"])
                for percent in (50, 95, 99):
                    rank = math.ceil(len(samples) * percent / 100)
                    self.assertEqual(report["latency_ms"]["hold"][f"p{percent}"],
                                     samples[rank - 1] / 1000)

    def test_seed_rows_reconcile_with_inventory_and_delivery_counts(self):
        rows = read_seeds(OUTPUT / "faults.csv")
        self.assertEqual([int(row["seed"]) for row in rows], list(range(1, 201)))
        for row in rows:
            with self.subTest(seed=row["seed"]):
                self.assertEqual(row.pop("status"), "clean")
                counts = {key: int(value) for key, value in row.items()}
                self.assertTrue(all(value >= 0 for value in counts.values()))
                self.assertEqual(counts["planned_kills"], counts["kills"])
                self.assertEqual(counts["replay_restarts"], 1)
                self.assertGreater(counts["duplicate_deliveries"], 0)
                self.assertEqual(counts["events"] + counts["duplicate_deliveries"],
                                 counts["delayed_webhooks"])
                self.assertEqual(counts["reservations"], counts["confirmations"])
                self.assertEqual(counts["claimed"], counts["confirmed_units"])
                self.assertEqual(counts["planned_units"], counts["inventory"])
                self.assertEqual(counts["held"], 0)
                self.assertEqual(counts["violations"], sum(counts[key] for key in VIOLATIONS))
                self.assertEqual(counts["violations"], 0)


if __name__ == "__main__":
    unittest.main()
