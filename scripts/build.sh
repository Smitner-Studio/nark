#!/usr/bin/env bash
# Run cargo for this workspace: scripts/build.sh [COMMAND ...]. By itself it builds the app.
# Limits, all off unless set: NARK_JOBS, NARK_NICE (1 to 20), NARK_OFFLINE=1, NARK_FREE_GB of disk and NARK_FREE_MEMORY in percent or nothing is built, NARK_SHELL (a folder whose Nix shell has the compiler).
set -euo pipefail

root=$(CDPATH="" cd "$(dirname "$0")/.." && pwd)

no() {
  echo "build: $1; nothing is built" >&2
  exit 1
}

if [ -n "${NARK_FREE_GB:-}" ]; then
  free=$(df -k "$root" | awk 'NR == 2 { print $4 }')
  [ "$free" -ge $((NARK_FREE_GB * 1024 * 1024)) ] || no "less than $NARK_FREE_GB GB of disk are free"
fi
if [ -n "${NARK_FREE_MEMORY:-}" ]; then
  memory=$(sysctl -n kern.memorystatus_level)
  [ "$memory" -gt "$NARK_FREE_MEMORY" ] || no "only $memory% of memory is free"
fi

app=
if [ $# -eq 0 ]; then
  app="$root/target/debug/nark"
  began=$(mktemp)
  trap 'rm -f "${began:?}"' EXIT
  set -- build --locked -p nark
fi
what=$1
shift
run=(cargo "$what" --manifest-path "$root/Cargo.toml")
if [ -n "${NARK_OFFLINE:-}" ]; then
  export CARGO_NET_OFFLINE=true
  run+=(--offline)
fi
run+=("$@")
if [ -n "${NARK_SHELL:-}" ]; then
  cd "$NARK_SHELL"
  run=(nix develop --offline -c "${run[@]}")
else
  # Where rustup keeps another compiler for this folder, it is found from here.
  cd "$root"
  PATH="$PATH:$HOME/.cargo/bin"
  xcode-select -p > /dev/null 2>&1 || no "Apple's command line tools are missing, get them with: xcode-select --install"
  command -v cargo > /dev/null || no "cargo is missing, get it from https://rustup.rs"
fi
if [ -n "${NARK_NICE:-}" ]; then
  run=(nice -n "$NARK_NICE" "${run[@]}")
fi
if [ -n "${NARK_JOBS:-}" ]; then
  export CARGO_BUILD_JOBS=$NARK_JOBS
fi

export CARGO_TARGET_DIR="$root/target" CARGO_INCREMENTAL=0
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_OPT_LEVEL=1
"${run[@]}"
if [ -n "$app" ]; then
  if [ -n "$(find "$root/crates" "$root/Cargo.toml" "$root/Cargo.lock" -type f -newer "$began" | head -n 1)" ]; then
    echo "build: a source was changed meanwhile; run it again" >&2
    exit 1
  fi
  # Cargo leaves an app alone that is still right after a pull; scripts/bundle.sh goes by its time.
  touch "$app"
fi
