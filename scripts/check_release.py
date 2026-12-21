import json
import math
import re
import sys
from datetime import datetime
from pathlib import Path
from statistics import median


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def unique(items):
    result = dict(items)
    require(len(result) == len(items), "duplicate field")
    return result


def reject_constant(value):
    raise ValueError(f"nonstandard JSON constant: {value}")


def decode(line):
    return json.loads(line, object_pairs_hook=unique, parse_constant=reject_constant)


def positive(number):
    return type(number) in (float, int) and math.isfinite(number) and number > 0


def exact(actual, expected):
    return json.dumps(actual, sort_keys=True) == json.dumps(expected, sort_keys=True)


def metrics(report):
    samples = report["hold_latency_us"]
    require(type(samples) is list and len(samples) == 128, "sample count")
    require(all(type(x) is int and x > 0 for x in samples), "sample value")
    ordered = sorted(samples)
    ms = {f"p{p}": ordered[math.ceil(128 * p / 100) - 1] / 1000 for p in (50, 95, 99)}
    require(exact(report["latency_ms"], {"hold": ms}), "latency mismatch")
    elapsed = report["elapsed_seconds"]
    require(positive(elapsed), "elapsed time")
    budget_us = elapsed * 1_000_000
    budget_us += 2 * math.ulp(budget_us)
    require(ordered[-1] <= budget_us, "longest hold exceeds elapsed time")
    require(sum(samples) <= report["concurrency"] * budget_us, "total hold time exceeds capacity")
    rate = 128 / elapsed
    claimed = report["goodput_units_per_second"]
    require(positive(claimed) and math.isclose(rate, claimed, rel_tol=1e-12), "goodput")
    return [*ms.values(), rate]


def check_row(row, index, level, commit):
    require(set(row) == {"index", "exit", "wall_seconds", "counts", "report"}, "run fields")
    require(exact(row["index"], index) and exact(row["exit"], 0), "order or exit")
    require(exact(row["counts"], [128] * 6), "SQL reconciliation")
    report = row["report"]
    params = dict(customers=128, units=128, concurrency=level)
    expected = dict(**params, parameters=params, git_commit=commit, kind="load",
                    label="measured", seeds=[], errors=0, confirmed_units=128,
                    violations=dict(double_confirmation=0, idempotency_mismatch=0,
                                    lost_confirmation=0, oversell=0))
    for key, value in expected.items():
        require(exact(report[key], value), key)
    require(set(report) == expected.keys() | {"machine", "elapsed_seconds", "hold_latency_us",
            "latency_ms", "goodput_units_per_second"}, "report fields")
    machine = report["machine"]
    require(isinstance(machine, str) and machine.strip(), "machine")
    values = metrics(report)
    require(positive(row["wall_seconds"]) and row["wall_seconds"] >= report["elapsed_seconds"],
            "wall time")
    return values


def check_runs(rows, commit):
    order = [8, 1, 8, 32, 8, 32, 1, 32, 1, 8]
    require(len(rows) == len(order), "incomplete or extra runs")
    groups = {1: [], 8: [], 32: []}
    invalid = []
    for index, (row, level) in enumerate(zip(rows, order)):
        try:
            values = check_row(row, index, level, commit)
            if index:
                groups[level].append(values)
        except (ValueError, KeyError, TypeError, OverflowError) as error:
            invalid.append(f"{index} ({error})")
    require(not invalid, f"{len(invalid)} invalid runs: {invalid}")
    return groups


def audit(path):
    header, *rows = map(decode, path.read_text().splitlines())
    require(re.fullmatch("[0-9a-f]{40}", header["commit"]), "revision")
    for name in ("service", "harness", "lock"):
        require(re.fullmatch("[0-9a-f]{64}", header[name]), name)
    require(header["settings"] == "127.0.0.1|on|on|on", "cluster settings")
    require(header["profile"] == "release", "profile")
    smoke = header["smoke"]
    require(isinstance(smoke, dict) and set(smoke) == {
        "counts", "startup_seconds", "restart_seconds"
    }, "smoke fields")
    require(exact(smoke["counts"], [1] * 6), "smoke inventory")
    require(positive(smoke["startup_seconds"]) and positive(smoke["restart_seconds"]), "startup")
    for name in ("system", "rust", "cargo", "python", "postgres", "utc"):
        require(isinstance(header.get(name), str) and header[name].strip(), name)
    stamp = header["utc"]
    require(re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}"
                         r"(?:\.[0-9]{1,6})?(?:Z|\+00:00)", stamp), "utc")
    datetime.fromisoformat(stamp)
    groups = check_runs(rows, header["commit"])
    require(len({tuple(row["report"]["hold_latency_us"]) for row in rows}) == 10,
            "repeated sample series")
    require(len({row["report"]["machine"] for row in rows}) == 1, "machine changed")
    print("Valid warmup and 9 valid runs, 0 invalid, 0 errors, 0 violations")
    print("Concurrency | p50 ms | p95 ms | p99 ms | confirmed units/s")
    for level, values in groups.items():
        print(level, *[f"{median(v):.3f} ({min(v):.3f}-{max(v):.3f})"
                       for v in zip(*values)], sep=" | ")


if __name__ == "__main__":
    audit(Path(sys.argv[1] if len(sys.argv) > 1 else "results/49/load.jsonl"))
