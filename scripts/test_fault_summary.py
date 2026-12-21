import json
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

import fault_summary
from fault_summary import classify


class CampaignTests(unittest.TestCase):
    def test_only_complete_integer_reports_can_pass(self):
        keys = ("inventory_mismatch oversell double_confirmation idempotency_mismatch "
                "lost_confirmation unexpected_confirmation webhook_mismatch").split()
        valid = dict.fromkeys(keys, 0)
        plan = dict(drop=dict(units=3), kills=[1], restart_before_first_duplicate=1)
        report = dict(seeds=[1], runs=1, recovery_ms=dict(p50=1, p95=2),
                      injected=dict(kills=2, duplicate_deliveries=3, delayed_webhooks=6,
                                    late_webhooks=1, replay_restarts=1))
        with TemporaryDirectory() as directory, patch.object(fault_summary, "ROOT", Path(directory)), \
                patch("fault_summary.subprocess.check_output", return_value="3|1|1|2|2|3|0"), \
                patch.object(fault_summary, "password", return_value="test"):
            (Path(directory) / "1.status").write_text("100 0")

            def status(raw=None):
                (Path(directory) / "1.json").write_text(raw or json.dumps(report))
                return fault_summary.audit(dict(seed=1, plan=plan))["status"]

            self.assertEqual(status(), "invalid")
            for bad in [None, [], {}, dict(valid, extra=0),
                        *[{k: 0 for k in keys if k != missing} for missing in keys],
                        *[dict(valid, oversell=x) for x in (False, True, -1, 0.0, None, "0")]]:
                with self.subTest(bad=bad):
                    report["violations"] = bad
                    self.assertEqual(status(), "invalid")
            report["violations"] = valid
            self.assertEqual(status(), "clean")
            duplicate = json.dumps(report).replace('"oversell": 0', '"oversell": 1, "oversell": 0')
            self.assertEqual(status(duplicate), "invalid")
            for field, bad in (("runs", True), ("seeds", [True]), ("runs", 1.0), ("seeds", [1.0])):
                with self.subTest(field=field, bad=bad):
                    self.assertEqual(status(json.dumps(dict(report, **{field: bad}))), "invalid")
            for key in keys:
                report["violations"] = dict(valid, **{key: 1})
                self.assertEqual(status(), "violation")

    def test_missing_coverage_invalidates_seed(self):
        for field in ("kills", "duplicate_deliveries", "delayed_webhooks"):
            row = dict(kills=2, duplicate_deliveries=3, delayed_webhooks=6)
            row[field] = 0
            self.assertEqual(classify(row, 2), "invalid")

    def test_violation_is_not_an_invalid_run(self):
        row = dict(kills=2, duplicate_deliveries=3, delayed_webhooks=6,
                   events=3, reservations=1, confirmations=1, claimed=2,
                   confirmed_units=1, inventory=3, planned_units=3, held=0, violations=0)
        self.assertEqual(classify(row, 2), "violation")
        row["confirmed_units"] = 2
        self.assertEqual(classify(row, 2), "clean")
        row["violations"] = 1
        self.assertEqual(classify(row, 2), "violation")


if __name__ == "__main__":
    unittest.main()
