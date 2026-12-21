import unittest
from unittest.mock import patch

import recovery
from disposable import cluster
from local_release import SERVICE


class RecoveryTests(unittest.TestCase):
    def corrupt(self, sql, delivery, reason):
        original = recovery.request
        deliveries = 0

        def request(port, path, *args, **kwargs):
            nonlocal deliveries
            result = original(port, path, *args, **kwargs)
            if path == "/v1/payments/webhook":
                deliveries += 1
                if deliveries == delivery:
                    db.sql(sql)
            return result

        with self.assertRaisesRegex(RuntimeError, reason):
            with cluster() as db, patch.object(recovery, "request", request):
                recovery.smoke(db, SERVICE)
        self.assertEqual(deliveries, delivery)
        self.assertFalse(db.directory.exists())

    def test_before_duplicate(self):
        for sql, reason in (
            ("update holds set payment='none'", "inventory mismatch"),
            ("update webhook_events set type='payment.failed'", "inventory mismatch"),
            ("delete from webhook_events", "inventory mismatch"),
            ("update webhook_events set response='{}'", "receipt mismatch"),
            ("update units set state='held', confirmation_hold_id=null", "inventory mismatch"),
        ):
            with self.subTest(sql=sql):
                self.corrupt(sql, 1, reason)

    def test_after_duplicate(self):
        self.corrupt("update holds set payment='none'", 2, "inventory mismatch")


if __name__ == "__main__":
    unittest.main()
