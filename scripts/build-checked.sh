#!/usr/bin/env bash
# Linux release build: runs `tauri build`, then checks every AppImage before
# tauri-action uploads it. v0.19.2 shipped an AppImage whose launcher
# (AppRun.wrapped) was a CDN error page instead of a program: the build
# downloads it and never checks it. A bad AppImage fails the release here.
# release.yml passes this as tauri-action's tauriScript, so it's called as
# `bash scripts/build-checked.sh build <args>`.
set -euo pipefail

npx tauri "$@"

images=(target/release/bundle/appimage/*.AppImage)
if [[ ! -f "${images[0]}" ]]; then
  echo "No AppImage was built." >&2
  exit 1
fi

fail() { echo "::error::Broken AppImage $(basename "$image"): $1" >&2; exit 1; }

# The first 4 bytes, as hex. ELF programs start with 7f454c46, scripts with "#!" (2321).
magic() { head -c 4 "$1" | od -An -tx1 | tr -d ' \n'; }

for image in "${images[@]}"; do
  image="$(realpath "$image")"
  work="$(mktemp -d)"
  (cd "$work" && "$image" --appimage-extract >/dev/null) || fail "it doesn't unpack"
  root="$work/squashfs-root"

  [[ "$(magic "$root/usr/bin/pregsys-companion")" == 7f454c46 ]] || fail "usr/bin/pregsys-companion isn't a program"
  [[ "$(magic "$root/AppRun")" == 7f454c46 || "$(magic "$root/AppRun")" == 2321* ]] || fail "AppRun isn't a program or script"
  if [[ -e "$root/AppRun.wrapped" ]]; then
    [[ "$(magic "$root/AppRun.wrapped")" == 7f454c46 ]] || fail "AppRun.wrapped isn't a program"
  fi
  for hook in "$root"/apprun-hooks/*.sh; do
    [[ -e "$hook" ]] || continue
    [[ "$(magic "$hook")" == 2321* ]] || fail "$(basename "$hook") isn't a script"
  done
  # Anything that looks like a web page in the launch path means a download went wrong.
  if grep -qil '<html' "$root/AppRun" "$root"/AppRun.wrapped "$root"/apprun-hooks/*.sh 2>/dev/null; then
    fail "a launcher file is a web page"
  fi

  rm -rf "$work"
  echo "Checked $(basename "$image"): launcher and app are real programs."
done
