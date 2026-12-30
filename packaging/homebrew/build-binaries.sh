#!/usr/bin/env bash
# Build release `mochila` binaries and package each as
# <out-dir>/mochila-<version>-<os>-<arch>.tar.gz, with `moch` as a symlink to it (.zip
# with only mochila.exe for Windows, whose zips have no symlinks). Linux
# builds are static (musl), so they run on any distribution; the Windows build links
# the C runtime statically, so it needs no Visual C++ redistributable. Each platform
# builds on a runner of its OS.
#
# Usage: build-binaries.sh <version> <out-dir> <platform...>
# Platforms: darwin-arm64 darwin-x64 linux-x64 linux-arm64 windows-x64
set -euo pipefail

if [ "$#" -lt 3 ]; then
  echo "usage: $0 <version> <out-dir> <platform...>" >&2
  exit 2
fi

version="$1"
out_dir="$2"
shift 2

repo_root="$(cd "$(dirname "$0")/../.." && pwd)"
mkdir -p "$out_dir"
out_dir="$(cd "$out_dir" && pwd)"

for platform in "$@"; do
  case "$platform" in
    darwin-arm64) target=aarch64-apple-darwin ;;
    darwin-x64) target=x86_64-apple-darwin ;;
    linux-x64) target=x86_64-unknown-linux-musl ;;
    linux-arm64) target=aarch64-unknown-linux-musl ;;
    windows-x64) target=x86_64-pc-windows-msvc ;;
    *)
      echo "unknown platform $platform" >&2
      exit 2
      ;;
  esac
  rustup target add "$target"
  if [ "$platform" = windows-x64 ]; then
    RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --locked -p mochila \
      --target "$target" --manifest-path "$repo_root/Cargo.toml"
    archive="$out_dir/mochila-$version-$platform.zip"
    rm -f "$archive"
    (cd "$repo_root/target/$target/release" && 7z a -tzip -bso0 "$archive" mochila.exe)
  else
    cargo build --release --locked -p mochila --target "$target" --manifest-path "$repo_root/Cargo.toml"
    archive="$out_dir/mochila-$version-$platform.tar.gz"
    ln -sf mochila "$repo_root/target/$target/release/moch"
    tar -czf "$archive" -C "$repo_root/target/$target/release" mochila moch
  fi
  echo "built $archive"
done
