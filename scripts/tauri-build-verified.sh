#!/usr/bin/env bash
set -euo pipefail

if [[ "${1:-}" != "build" ]]; then
  echo "Expected tauri-action to invoke this script with the build command." >&2
  exit 2
fi

node node_modules/@tauri-apps/cli/tauri.js "$@"

mapfile -t images < <(find target/release/bundle/appimage -maxdepth 1 -name '*.AppImage' -type f -print)
if (( ${#images[@]} == 0 )); then
  echo "No AppImage was built." >&2
  exit 1
fi

for image in "${images[@]}"; do
  image="$(realpath "$image")"
  tmp="$(mktemp -d)"
  if ! (cd "$tmp" && "$image" --appimage-extract >/dev/null); then
    rm -rf "$tmp"
    echo "Could not extract AppImage: $image" >&2
    exit 1
  fi

  for binary in "$tmp/squashfs-root/AppRun.wrapped" "$tmp/squashfs-root/usr/bin/pregsys-companion"; do
    if [[ ! -f "$binary" ]]; then
      rm -rf "$tmp"
      echo "Missing expected AppImage binary: $binary" >&2
      exit 1
    fi
    magic="$(head -c 4 "$binary" | od -An -tx1 | tr -d '[:space:]')"
    if [[ "$magic" != "7f454c46" ]]; then
      rm -rf "$tmp"
      echo "AppImage payload is not ELF: $binary" >&2
      exit 1
    fi
  done

  rm -rf "$tmp"
  echo "Verified AppImage: $(basename "$image")"
done
