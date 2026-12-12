#!/usr/bin/env bash
set -euo pipefail

profile="${1:-debug}"
out_dir="${2:-artifacts/release}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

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

bundle="$root/$out_dir"
rm -rf "$bundle"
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

for report in load.json faults.json fairness.json; do
  if [ -f "$root/artifacts/$report" ]; then
    cp "$root/artifacts/$report" "$bundle/web/dist/data/"
  fi
done

echo "Packaged DropQueue ($profile) into $bundle"
