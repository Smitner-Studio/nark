#!/usr/bin/env bash
# Check what needs no Mac: the format of all code, and clippy and every test of agents, flow, marks and
# seen. Elsewhere than on a Mac clippy looks at the app too, which is only read there and not built. It
# takes the cargo that is there, or else the one flake.nix names. Its last line is `libs: ok ...` or
# `libs: RED ...`.
set -uo pipefail

root=$(CDPATH="" cd "$(dirname "$0")/.." && pwd)
cd "$root" || exit 1

red() {
  echo "libs: RED, $1"
  exit 1
}

if ! command -v cargo > /dev/null; then
  [ -z "${NARK_LIBS:-}" ] || red "the shell of flake.nix has no cargo"
  command -v nix > /dev/null || red "neither cargo nor nix is there"
  export NARK_LIBS=1
  nix develop "$root" -c true || red "nix cannot make the shell of flake.nix"
  exec nix develop "$root" -c "$root/scripts/libs.sh"
fi

libs=(-p agents -p flow -p marks -p seen)
bad=()
without=
said=$(mktemp)
trap 'rm -f "${said:?}"' EXIT

# Warnings are counted here, so that one crate does not keep the next one from being looked at.
clippy() {
  local -a of
  cargo clippy --locked --all-targets --message-format short "$@" 2>&1 | tee -a "$said"
  of=("${PIPESTATUS[@]}")
  [ "${of[0]}" = 0 ]
}

cargo fmt --all --check || bad+=(format)
clippy "${libs[@]}" || bad+=(clippy)
if [ "$(uname)" != Darwin ]; then
  mac=aarch64-apple-darwin
  if [ -d "$(rustc --print target-libdir --target "$mac")" ]; then
    clippy --workspace --target "$mac" || bad+=("the Mac app")
  else
    without=", without the Mac app: rustup target add $mac"
  fi
fi
if grep -qE '(^|: )(warning|error)' "$said"; then bad+=(clippy); fi
cargo test --locked "${libs[@]}" --no-fail-fast || bad+=(tests)
# Once more at the end, where one looks first.
case " ${bad[*]:-} " in *" clippy "*) grep -E '^crates/' "$said" | sort -u ;; esac
[ ${#bad[@]} -eq 0 ] || red "${bad[*]}"
echo "libs: ok, $(cargo --version)$without"
