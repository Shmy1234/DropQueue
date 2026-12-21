from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import os
import subprocess

root = Path("target/runs47")
password = Path("target/dq47.key").read_text().strip()
url = f"postgresql://dq47:{password}@127.0.0.1:58472/postgres"
binary = Path("target/debug/dropqueue-harness.exe").resolve()


def measure(seed):
    report = root / f"{seed}.json"
    with (root / f"{seed}.log").open("w") as log:
        process = subprocess.Popen([
            binary, "faults", "--seeds", f"{seed}-{seed}",
            "--database-url", url, "--service-bin", "target/debug/dropqueue.exe",
            "--report", str(report),
        ], stderr=log)
        status = process.wait()
    (root / f"{seed}.status").write_text(f"{process.pid} {status}")
    print(seed, status, flush=True)


def main():
    directory = subprocess.check_output([
        "psql", "-XAtw", "-h", "127.0.0.1", "-p", "58472", "-U", "dq47",
        "-d", "postgres", "-c", "show data_directory",
    ], text=True, env=dict(os.environ, PGPASSWORD=password))
    if not Path(directory.strip()).samefile("target/pg47"):
        raise SystemExit("Unexpected PostgreSQL cluster")
    root.mkdir(exist_ok=False)
    with ThreadPoolExecutor(max_workers=8) as workers:
        list(workers.map(measure, range(1, 201)))


if __name__ == "__main__":
    main()
