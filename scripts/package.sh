#!/usr/bin/env bash
set -euo pipefail

profile="${1:-debug}"
out_dir="${2:-artifacts/release}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

case "$profile" in
  debug|release) ;;
  *) echo "Unsupported profile: $profile (expected debug or release)" >&2; exit 1 ;;
esac

if [ -z "$out_dir" ] || [[ "$out_dir" = /* ]] || [[ "$out_dir" == *".."* ]]; then
  echo "out_dir must be a relative path under artifacts/release or artifacts/portable without '..'" >&2
  exit 1
fi

normalized="${out_dir%/}"
case "$normalized" in
  artifacts/release|artifacts/portable|artifacts/release/*|artifacts/portable/*) ;;
  *) echo "out_dir must be inside artifacts/release or artifacts/portable: $out_dir" >&2; exit 1 ;;
esac

check_no_symlink() {
  local target="$1"
  if [ -L "$target" ]; then
    echo "Refusing symlink path: $target" >&2
    exit 1
  fi
}

check_no_symlink "$root/artifacts"
current="$root"
IFS='/' read -r -a parts <<< "$normalized"
for segment in "${parts[@]}"; do
  current="$current/$segment"
  check_no_symlink "$current"
done
out_path="$current"

export CARGO_BUILD_JOBS=1
cargo_args=(build --locked --bins)
if [ "$profile" = "release" ]; then
  cargo_args+=(--release)
fi
cargo "${cargo_args[@]}"

(
  cd "$root/web"
  export GOMAXPROCS=1
  if [ ! -d node_modules ]; then
    npm ci --ignore-scripts
  fi
  npm run build
)

mkdir -p "$out_path"
stamp="$(date -u +%Y%m%dT%H%M%SZ)"
bundle="$out_path/dropqueue-$profile-$stamp-$$"
mkdir -p "$bundle/web/dist/data"

suffix=""
if [ -f "$root/target/$profile/dropqueue.exe" ]; then
  suffix=".exe"
fi

cp "$root/target/$profile/dropqueue$suffix" "$bundle/"
cp "$root/target/$profile/dropqueue-harness$suffix" "$bundle/"
cp -R "$root/web/dist/." "$bundle/web/dist/"
cp "$root/.env.example" "$bundle/"
cp "$root/README.md" "$bundle/"
cp "$root/LICENSE" "$bundle/"

for report in load.json faults.json fairness.json; do
  if [ -f "$root/artifacts/$report" ]; then
    cp "$root/artifacts/$report" "$bundle/web/dist/data/"
  fi
done

cat > "$bundle/RUN.md" <<'EOF'
# Running DropQueue from a standalone bundle

1. Copy `.env.example` to `.env` and set `DATABASE_URL` to a PostgreSQL 16+ database plus unique `OPERATOR_API_KEY`, `SESSION_SECRET`, and `PAYMENT_WEBHOOK_SECRET` values.
2. Set `STATIC_DIR` to the extracted `web/dist` directory so `dropqueue` serves the responsive operator workspace on `/` alongside `/healthz` and `/v1/*`.
3. Start the service:
   - Windows: `.\dropqueue.exe`
   - Linux/macOS: `./dropqueue`
4. Verify health at `GET http://127.0.0.1:8080/healthz` and open `http://127.0.0.1:8080/`.
5. Optional fairness simulation without PostgreSQL:
   - Windows: `.\dropqueue-harness.exe fairness --seeds 1-30 --customers 2000 --units 200 --report web\dist\data\fairness.json`
   - Linux/macOS: `./dropqueue-harness fairness --seeds 1-30 --customers 2000 --units 200 --report web/dist/data/fairness.json`
EOF

zip_path="$out_path/dropqueue-$profile.zip"
check_no_symlink "$zip_path"
if command -v zip >/dev/null 2>&1; then
  (cd "$bundle" && zip -qr "$zip_path" .)
elif command -v python3 >/dev/null 2>&1; then
  python3 -c 'import os,sys,zipfile
src,dst=sys.argv[1],sys.argv[2]
with zipfile.ZipFile(dst,"w",zipfile.ZIP_DEFLATED) as zf:
  for r,_,fs in os.walk(src):
    for f in fs:
      p=os.path.join(r,f)
      zf.write(p,os.path.relpath(p,src))' "$bundle" "$zip_path"
else
  echo "zip or python3 is required to create $zip_path" >&2
  exit 1
fi

echo "Packaged DropQueue ($profile) into $bundle"
echo "Archive: $zip_path"
