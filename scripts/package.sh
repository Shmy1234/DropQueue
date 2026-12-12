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

cp "$root/docs/RUN.md" "$bundle/"
zip_path="$out_path/dropqueue-$profile.zip"
check_no_symlink "$zip_path"
python_bin=python3
if command -v python >/dev/null && python -c 'import sys; sys.exit(sys.version_info < (3, 9))'; then
  python_bin=python
fi
"$python_bin" "$root/scripts/archive_bundle.py" "$bundle" "$zip_path"

echo "Packaged DropQueue ($profile) into $bundle"
echo "Archive: $zip_path"
