from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import csv
import json
import os
from pathlib import Path
import subprocess

ROOT = Path("target/runs47")
OUTPUT = Path("results/47")
QUERY = """
select (select count(*) from webhook_events),
       (select count(*) from holds where state = 'confirmed'),
       (select count(*) from confirmations),
       (select coalesce(sum(quantity), 0) from holds where state = 'confirmed'),
       count(*) filter (where state = 'confirmed'), count(*),
       count(*) filter (where state = 'held')
from units
"""
FIELDS = "events reservations confirmations claimed confirmed_units inventory held".split()


VIOLATIONS = set("inventory_mismatch oversell double_confirmation idempotency_mismatch "
                 "lost_confirmation unexpected_confirmation webhook_mismatch".split())
INJECTED = set("kills replay_restarts duplicate_deliveries delayed_webhooks late_webhooks".split())


def password():
    return Path("target/dq47.key").read_text().strip()


def unique_fields(pairs):
    fields = dict(pairs)
    if len(fields) != len(pairs):
        raise ValueError("duplicate report field")
    return fields


def counters(value, keys):
    return (isinstance(value, dict) and value.keys() == keys
            and all(type(n) is int and n >= 0 for n in value.values()))


def classify(row, planned_kills):
    if (row["kills"] != planned_kills or not row["duplicate_deliveries"]
            or not row["delayed_webhooks"]):
        return "invalid"
    consistent = (
        row["events"] + row["duplicate_deliveries"] == row["delayed_webhooks"]
        and row["reservations"] == row["confirmations"]
        and row["claimed"] == row["confirmed_units"]
        and row["inventory"] == row["planned_units"]
        and not row["held"] and not row["violations"]
    )
    return "clean" if consistent else "violation"


def audit(item):
    seed = item["seed"]
    plan = item["plan"]
    row = dict(seed=seed, status="invalid", planned_units=plan["drop"]["units"],
               planned_kills=len(plan["kills"]) + plan["restart_before_first_duplicate"])
    try:
        pid, status = map(int, (ROOT / f"{seed}.status").read_text().split())
        if status:
            return row
        report = json.loads((ROOT / f"{seed}.json").read_text(), object_pairs_hook=unique_fields)
        if (not isinstance(report, dict) or report["seeds"] != [seed] or type(report["seeds"][0]) is not int
                or type(report["runs"]) is not int or report["runs"] != 1):
            return row
        if (not counters(report.get("violations"), VIOLATIONS)
                or not counters(report["injected"], INJECTED)
                or report["injected"]["replay_restarts"] != 1
                or not counters(report["recovery_ms"], {"p50", "p95"})):
            return row
        row.update(report["injected"])
        row.update(report["violations"])
        row["recovery_p50_ms"] = report["recovery_ms"]["p50"]
        row["recovery_p95_ms"] = report["recovery_ms"]["p95"]
        row["violations"] = sum(report["violations"].values())
        values = subprocess.check_output([
            "psql", "-XAtw", "-h", "127.0.0.1", "-p", "58472", "-U", "dq47",
            "-d", f"dq_faults_{pid}_{seed}", "-c", QUERY,
        ], text=True, env=dict(os.environ, PGPASSWORD=password()))
        row.update(zip(FIELDS, map(int, values.split("|")), strict=True))
        row["status"] = classify(row, row["planned_kills"])
    except (TypeError, OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        print(seed, type(error).__name__)
    return row


def main():
    plans = subprocess.check_output([
        Path("target/debug/dropqueue-harness.exe").resolve(), "faults",
        "--seeds", "1-200", "--plan-only",
    ], text=True)
    with ThreadPoolExecutor(max_workers=4) as pool:
        rows = list(pool.map(audit, map(json.loads, plans.splitlines())))
    if [row["seed"] for row in rows] != list(range(1, 201)):
        raise ValueError("unexpected seed range")
    columns = list(dict.fromkeys(key for row in rows for key in row))
    with (OUTPUT / "faults.csv").open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=columns, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    print(Counter(row["status"] for row in rows))
    print({key: sum(row[key] for row in rows if row["status"] != "invalid")
           for key in columns[2:] if not key.startswith("recovery_")})
    worst = sorted(row["recovery_p95_ms"] for row in rows if row["status"] != "invalid")
    if worst:
        for percentile in (50, 95):
            print(f"Slowest recovery per seed p{percentile} (ms)", worst[(len(worst) * percentile - 1) // 100])
    if any(row["status"] != "clean" for row in rows):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
