import csv
import json
import math
import unittest

from fault_summary import OUTPUT, VIOLATIONS, unique_fields


class Measurements(unittest.TestCase):
    def test_debug_hold_samples_reproduce_every_percentile(self):
        for concurrency in (1, 8, 32):
            with self.subTest(concurrency=concurrency):
                path = OUTPUT / f"load-{concurrency}.json"
                report = json.loads(path.read_text(), object_pairs_hook=unique_fields)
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
        with (OUTPUT / "faults.csv").open(newline="") as stream:
            rows = list(csv.DictReader(stream))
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
