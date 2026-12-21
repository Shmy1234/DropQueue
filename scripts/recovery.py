import hmac
import json
import secrets
import subprocess
from contextlib import contextmanager
from http.client import HTTPConnection
from time import perf_counter

from disposable import local_environment

NOW = "2030-01-01T00:00:00Z"


def request(port, path, body=None, token=None, key=None, signature=None, expected=200):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    if key:
        headers["Idempotency-Key"] = key
    if signature:
        headers["DropQueue-Signature"] = signature
    client = HTTPConnection("127.0.0.1", port, timeout=15)
    try:
        client.request("GET" if body is None else "POST", path, body, headers)
        response = client.getresponse()
        if response.status != expected:
            raise RuntimeError(f"{path} returned {response.status}")
        return json.loads(response.read())
    finally:
        client.close()


@contextmanager
def service(binary, env):
    started = perf_counter()
    with subprocess.Popen([binary], env=env, stdout=subprocess.PIPE, text=True) as child:
        try:
            host, port = json.loads(child.stdout.readline())["addr"].split(":")
            if host != "127.0.0.1":
                raise RuntimeError("unexpected listener")
            request(int(port), "/healthz")
            request(int(port), "/v1/test/clock", json.dumps(dict(now=NOW)), env["OPERATOR_API_KEY"])
            yield int(port), perf_counter() - started
        finally:
            child.kill()
            child.wait()


def reserve(port, operator):
    drop = dict(name="smoke", units=1, unit_price_minor=2500, currency="USD",
                opens_at=NOW, lottery_window_seconds=0, hold_ttl_seconds=1800,
                admission_ttl_seconds=3600, max_units_per_customer=1, admission_batch=1)
    created = request(port, "/v1/drops", json.dumps(drop), operator, "smoke-create", expected=201)
    path = f"/v1/drops/{created['drop_id']}/entries"
    entry = request(port, path, '{"customer_ref":"buyer"}', key="smoke-entry", expected=201)
    token = entry["entry_token"]
    if request(port, "/v1/entries/me", token=token)["status"] != "admitted":
        raise RuntimeError("expected admission")
    hold = request(port, "/v1/holds", '{"quantity":1}', token, "smoke-hold", expected=201)
    return token, json.dumps(dict(event_id="smoke-payment", type="payment.succeeded",
                                  hold_id=hold["hold_id"], amount_minor=2500, currency="USD"))


def verify_purchase(db, port, token, event, paid):
    if request(port, "/v1/entries/me", token=token)["status"] != "purchased":
        raise RuntimeError("purchase lost")
    counts = db.counts("postgres")
    if counts != [1] * 6:
        raise RuntimeError(f"inventory mismatch {counts}")
    receipt = db.sql("""
        select json_build_array(w.event_id, w.hold_id, h.amount_minor, h.currency, w.response)
        from webhook_events w join holds h on h.id=w.hold_id
    """)
    expected = json.loads(event)
    order = [expected[key] for key in ("event_id", "hold_id", "amount_minor", "currency")]
    *stored, response = json.loads(receipt)
    if stored != order or json.loads(response) != paid:
        raise RuntimeError("receipt mismatch")
    return counts


def smoke(db, binary):
    secret = secrets.token_hex(24)
    env = dict(local_environment(), APP_ENV="test", CLOCK_MODE="manual", RANDOM_SEED="1",
               DATABASE_URL=db.url, BIND_ADDR="127.0.0.1:0", LOG_LEVEL="error",
               JOIN_RATE_LIMIT_PER_MINUTE="100", OPERATOR_API_KEY=secrets.token_hex(24),
               PAYMENT_WEBHOOK_SECRET=secret, SESSION_SECRET=secrets.token_hex(24))
    path = "/v1/payments/webhook"
    with service(binary, env) as (port, startup):
        token, event = reserve(port, env["OPERATOR_API_KEY"])
        digest = hmac.digest(secret.encode(), b"1893456000." + event.encode(), "sha256")
        signature = "t=1893456000,v1=" + digest.hex()
        paid = request(port, path, event, signature=signature)
        if paid["event_id"] != "smoke-payment" or paid["outcome"] != "confirmed":
            raise RuntimeError("payment rejected")
    with service(binary, env) as (port, restart):
        verify_purchase(db, port, token, event, paid)
        if request(port, path, event, signature=signature) != paid:
            raise RuntimeError("changed replay")
        counts = verify_purchase(db, port, token, event, paid)
    print("Entry admitted, hold confirmed, replay matched after restart, one unit reconciled")
    return dict(startup_seconds=startup, restart_seconds=restart, counts=counts)
