import socket
import unittest

from disposable import cluster


class CleanupTest(unittest.TestCase):
    def test_failure_stops_private_cluster_and_removes_files(self):
        with self.assertRaisesRegex(RuntimeError, "injected"):
            with cluster() as db:
                self.assertTrue(db.directory.is_dir())
                self.assertEqual(db.sql("select 1"), "1")
                raise RuntimeError("injected")
        self.assertFalse(db.directory.exists())
        with socket.socket() as probe:
            self.assertNotEqual(probe.connect_ex(("127.0.0.1", db.port)), 0)


if __name__ == "__main__":
    unittest.main()
