#!/usr/bin/env bash
# task package: build what a person with Nix starts with one line, and see that it needs nothing of the
# shell it is built in: without a desk it says so. A launcher finds it, too. Its last line is
# `package: ok ...` or `package: RED ...`.
set -uo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)

red() {
  echo "package: RED, $1"
  exit 1
}

built=$(nix build --no-link --print-out-paths "path:$root?dir=crates/wayland") || red "it does not build"
said=$(env -i "$built/bin/nark-linux" 2>&1)
code=$?
[ "$code" = 2 ] && [[ $said = "nark-linux: no Wayland desk: "* ]] || red "code $code without a desk, and it says: $said"
[[ $("$built/bin/nark-linux" --version) =~ ^Nark\ [0-9.]+$ ]] || red "it does not say its version"
share=$built/share
grep -q '^Exec=.*nark-linux' "$share/applications/nark.desktop" || red "no launcher finds it"
[ -s "$share/icons/hicolor/scalable/apps/nark.svg" ] || red "a launcher finds no picture for it"
echo "package: ok, $built, and without a desk it says: $said"
