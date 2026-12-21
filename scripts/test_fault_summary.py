import unittest

from fault_summary import classify


class CampaignTests(unittest.TestCase):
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
