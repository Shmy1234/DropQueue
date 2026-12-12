import json
import os
import secrets
import subprocess
import sys
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen


def check(root, mode):
    operator = secrets.token_hex(32)
    env = dict(os.environ, APP_ENV=mode, BIND_ADDR="127.0.0.1:0",
               SESSION_SECRET=secrets.token_hex(32), OPERATOR_API_KEY=operator,
               PAYMENT_WEBHOOK_SECRET=secrets.token_hex(32), RANDOM_SEED="42",
               CLOCK_MODE="system", LOG_LEVEL="error", STATIC_DIR="web/dist",
               JOIN_RATE_LIMIT_PER_MINUTE="30")
    binary = root / ("dropqueue.exe" if os.name == "nt" else "dropqueue")
    with subprocess.Popen([binary], cwd=root, env=env, stdout=subprocess.PIPE) as service:
        try:
            origin = "http://" + json.loads(service.stdout.readline())["addr"]

            def call(path, token=None, body=None, expected=200, key=None):
                headers = {"Content-Type": "application/json"}
                if token:
                    headers["Authorization"] = "Bearer " + token
                if body is not None:
                    headers["Idempotency-Key"] = key or secrets.token_hex(16)
                data = None if body is None else json.dumps(body).encode()
                try:
                    response = urlopen(Request(origin + path, data, headers), timeout=10)
                except HTTPError as error:
                    response = error
                with response:
                    assert response.status == expected, (path, response.status)
                    if expected < 400:
                        return response.read() if path == "/" else json.load(response)

            assert b'id="root"' in call("/")
            call("/healthz")
            call("/v1/drops", expected=401)
            call("/v1/simulator", expected=200 if mode == "development" else 404)
            drop = call("/v1/drops", operator, {
                "name": "Packaged smoke", "units": 2, "currency": "USD",
                "opens_at": "2026-01-01T00:00:00Z", "unit_price_minor": 100,
                "lottery_window_seconds": 0}, 201)
            path = "/v1/drops/" + drop["drop_id"]
            public = call(path)
            assert public["phase"] == "fifo" and public["units_available"] == 2
            assert any(item["drop_id"] == drop["drop_id"] for item in call("/v1/drops", operator)["drops"])
            token = call(path + "/entries", None, {"customer_ref": "sample"}, 201)["entry_token"]
            assert call("/v1/entries/me", token)["status"] == "admitted"
            key = secrets.token_hex(16)
            hold = call("/v1/holds", token, {"quantity": 1}, 201, key)
            assert hold == call("/v1/holds", token, {"quantity": 1}, 201, key)
            assert hold["status"] == "held"
            endpoint = "/v1/holds/" + hold["hold_id"]
            if mode == "development":
                call(endpoint + "/simulate", None, {}, 401)
                for _ in range(2):
                    call(endpoint + "/simulate", token, {})
                assert call(endpoint, token)["status"] == "confirmed"
            else:
                call(endpoint + "/simulate", token, {}, 404)
                call(endpoint + "/release", token, {})
            audit = call(path + "/audit", operator)
            assert not audit["violations"] and audit["held"] == 0
            assert audit["confirmed"] == int(mode == "development")
            assert call(path + "/board", operator)["entries"]
            print(mode, "packaged transaction passed")
        finally:
            service.terminate()
            service.wait(timeout=10)


if __name__ == "__main__":
    for environment in ("production", "development"):
        check(Path(sys.argv[1]).resolve(), environment)
