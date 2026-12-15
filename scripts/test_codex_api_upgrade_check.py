import json
import sqlite3
import tempfile
import unittest
from contextlib import closing
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
from threading import Thread
from unittest.mock import patch

import codex_api_upgrade_check as check


class UpgradeChecks(unittest.TestCase):
    def test_read_only_metadata(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "test #1.sqlite"
            with self.assertRaises(FileNotFoundError):
                check.inspect_identity(path)
            self.assertFalse(path.exists())
            with closing(sqlite3.connect(path)) as db:
                db.execute("CREATE TABLE sample (id TEXT)")
            with self.assertRaises(ValueError):
                check.inspect_identity(path)
            with closing(sqlite3.connect(path)) as db:
                db.execute("CREATE TABLE native_identity_v1 (id TEXT)")
                db.execute("INSERT INTO native_identity_v1 VALUES ('private fixture')")
                db.commit()
            before = path.read_bytes()
            result = check.inspect_identity(path)
            self.assertFalse(result["over_archive_budget"])
            self.assertEqual(result["database_bytes"], len(before))
            self.assertNotIn("private fixture", json.dumps(result))
            self.assertEqual(before, path.read_bytes())

    def test_maintenance_policy(self):
        def pressure(mb, free, mode=0):
            return check.storage_pressure(mb * check.MIB, free * check.MIB, mode)
        self.assertFalse(pressure(256, 0)["over_archive_budget"])
        self.assertTrue(pressure(257, 0)["over_archive_budget"])
        self.assertFalse(pressure(256, 64)["over_archive_budget"])
        self.assertTrue(pressure(257, 64)["over_archive_budget"])
        self.assertTrue(pressure(256, 64)["full_vacuum_threshold_met"])
        self.assertFalse(pressure(256, 64, 2)["full_vacuum_threshold_met"])

    @patch.dict("os.environ", {"JULING_UPGRADE_API_KEY": "synthetic"})
    def test_only_local_model_list_is_probed(self):
        requests = []

        class Handler(BaseHTTPRequestHandler):
            status = 200
            payload = {"data": []}

            def do_GET(self):
                requests.append((self.path, self.headers.get("Authorization")))
                self.send_response(self.status)
                self.end_headers()
                self.wfile.write(json.dumps(self.payload).encode())

            def log_message(self, *args):
                pass

        with HTTPServer(("127.0.0.1", 0), Handler) as server:
            thread = Thread(target=server.serve_forever, daemon=True)
            thread.start()
            try:
                port = server.server_port
                self.assertTrue(check.wait_for_api(port, 3)[0])
                Handler.payload = {"data": [{"id": " "}]}
                self.assertFalse(check.check_models(port, {}, 2)[0])
                for code in (401, 403):
                    Handler.status = code
                    self.assertEqual(check.wait_for_api(port, 3), (False, f"HTTP {code}"))
                self.assertEqual(len(requests), 4)
                self.assertEqual(requests[0], ("/v1/models", "Bearer synthetic"))
                self.assertTrue(all(path == "/v1/models" for path, _ in requests))
            finally:
                server.shutdown()
                thread.join()


if __name__ == "__main__":
    unittest.main()
