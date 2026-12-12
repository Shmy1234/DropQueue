import sys
from pathlib import Path
from tempfile import NamedTemporaryFile
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo


def archive(root, target):
    with NamedTemporaryFile(dir=target.parent, delete=False) as output:
        staging = Path(output.name)
    try:
        with ZipFile(staging, "w") as bundle:
            for file in sorted(root.rglob("*"), key=lambda path: path.as_posix()):
                name = file.relative_to(root).as_posix()
                if name.startswith("web/dist/data/") or not file.is_file():
                    continue
                info = ZipInfo(name)
                info.create_system = 3
                executable = name.removesuffix(".exe") in {"dropqueue", "dropqueue-harness"}
                info.external_attr = (0o100755 if executable else 0o100644) << 16
                bundle.writestr(info, file.read_bytes(), ZIP_DEFLATED)
            bundle.writestr(ZipInfo("web/dist/data/"), b"")
        staging.replace(target)
    finally:
        staging.unlink(missing_ok=True)


if __name__ == "__main__":
    archive(Path(sys.argv[1]), Path(sys.argv[2]))
