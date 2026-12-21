import os
import secrets
import shutil
import socket
import subprocess
import tempfile
from contextlib import contextmanager
from pathlib import Path


def local_environment():
    env = {k: v for k, v in os.environ.items()
           if not k.upper().startswith("PG") and not k.upper().endswith("PROXY")
           and k.upper() not in ("DATABASE_URL", "STATIC_DIR")}
    return dict(env, NO_PROXY="*")


class Database:
    def __init__(self, directory):
        self.directory = directory
        self.password = secrets.token_hex(24)
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            self.port = sock.getsockname()[1]
        self.url = f"postgresql://dq49:{self.password}@127.0.0.1:{self.port}/postgres"

    def sql(self, query, database="postgres"):
        return subprocess.check_output([
            "psql", "-XAtw", "-v", "ON_ERROR_STOP=1", "-h", "127.0.0.1",
            "-p", str(self.port), "-U", "dq49", "-d", database, "-c", query,
        ], text=True, env=dict(local_environment(), PGPASSWORD=self.password)).strip()

    def verify(self):
        if not Path(self.sql("show data_directory")).samefile(self.directory / "data"):
            raise RuntimeError("wrong cluster")
        self.settings = self.sql("""
            select current_setting('listen_addresses'), current_setting('fsync'),
                   current_setting('full_page_writes'), current_setting('synchronous_commit')
        """)
        if self.settings != "127.0.0.1|on|on|on":
            raise RuntimeError("unsafe settings")

    def counts(self, database):
        row = self.sql("""
            select (select count(*) from entries), (select count(*) from holds),
                   (select count(*) from webhook_events), (select count(*) from confirmations),
                   (select count(*) from units), count(distinct u.hold_id)
            from units u join holds h on u.hold_id=h.id
            join entries e on h.entry_id=e.id
            join confirmations c on c.hold_id=h.id
            join webhook_events w on w.event_id=c.event_id and w.hold_id=h.id
            where u.state='confirmed' and h.state='confirmed' and h.quantity=1
              and h.payment='paid' and w.type='payment.succeeded'
              and e.status='purchased' and w.outcome='confirmed'
        """, database)
        return list(map(int, row.split("|")))


@contextmanager
def cluster():
    Path("target").mkdir(exist_ok=True)
    directory = Path(tempfile.mkdtemp(dir="target", prefix="dq-private-")).resolve()
    data = directory / "data"
    key = directory / "key"
    control = ["pg_ctl", "-D", data, "-w"]
    env = local_environment()
    try:
        db = Database(directory)
        key.write_text(db.password + "\n", encoding="ascii")
        subprocess.run(["initdb", "-D", data, "-U", "dq49", "-A", "scram-sha-256",
                        "--pwfile", key, "-E", "UTF8", "--locale=C"],
                       check=True, env=env, stdout=subprocess.DEVNULL)
        key.unlink()
        options = f"-h 127.0.0.1 -p {db.port} -c unix_socket_directories="
        subprocess.run([*control, "-l", directory / "server.log", "-o", options, "start"],
                       check=True, env=env)
        db.verify()
        yield db
    finally:
        key.unlink(missing_ok=True)
        if (data / "postmaster.pid").exists():
            subprocess.run([*control, "-m", "fast", "stop"], check=True, env=env)
        shutil.rmtree(directory)
