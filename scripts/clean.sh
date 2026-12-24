#!/usr/bin/env bash
# Do what the README says in a fresh clone of this commit and with an empty home, then run every
# test and the self-test. It works in a folder of its own that goes away again, signs ad hoc and
# never opens the app. The pictures it draws stay in target/clean. The last line begins "clean: ok" if all of it went well.
set -euo pipefail

root=$(CDPATH="" cd "$(dirname "$0")/.." && pwd)
room=$(mktemp -d "${TMPDIR:-/tmp}/nark-clean.XXXXXX")
room=$(cd "$room" && pwd -P)
trap 'rm -rf "${room:?}"' EXIT

# The compiler and what it has fetched already are no settings of Nark's.
export CARGO_HOME=${CARGO_HOME:-$HOME/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}
if [ -n "${NARK_SHELL:-}" ]; then
  export XDG_CACHE_HOME=${XDG_CACHE_HOME:-$HOME/.cache} XDG_CONFIG_HOME=${XDG_CONFIG_HOME:-$HOME/.config}
fi
PATH="$PATH:$CARGO_HOME/bin"

git clone --quiet --no-hardlinks "$root" "$room/nark"
git -C "$room/nark" checkout --quiet --detach "$(git -C "$root" rev-parse HEAD)"
mkdir "$room/home" "$room/Applications"
export HOME="$room/home" IDENTITY=- NARK_INTO="$room/Applications"
cd "$room/nark"

# A line of the README or of docs/building.md, word for word as it stands there.
step() {
  grep -qxF "$1" README.md docs/building.md || { echo "clean: WRONG, no document says: $1" >&2; exit 1; }
  echo "clean: $1"
  bash -c "$1"
}
step "scripts/setup.sh"
version=$("$NARK_INTO/Nark.app/Contents/MacOS/nark" --version)
[[ $version == *"($(git rev-parse --short HEAD))" ]] || { echo "clean: WRONG, this is $version" >&2; exit 1; }
if [ -n "$(DYLD_PRINT_LIBRARIES=1 "$NARK_INTO/Nark.app/Contents/MacOS/nark" --version 2>&1 > /dev/null)" ]; then
  echo "clean: WRONG, another program could put a library of its own into the app" >&2
  exit 1
fi
# An update that changes nothing in the app itself has to go through, too.
touch crates/flow/tests/flow.rs
step "scripts/setup.sh"
step "scripts/build.sh test --locked --workspace"
step "target/debug/nark --selftest crates/nark/test/page.png target/selftest"
# The signed app as well: only there is the hardened runtime on.
"$NARK_INTO/Nark.app/Contents/MacOS/nark" --selftest crates/nark/test/page.png target/selftest-signed
scripts/build.sh run --locked -p marks --example proof -- "$PWD/target/proof"
rm -rf "${root:?}/target/clean"
mkdir -p "$root/target/clean"
cp -R target/selftest target/proof "$root/target/clean/"
if grep -rIlE '/Users/[a-z]+' --exclude-dir=target --exclude-dir=.git . | xargs grep -hoE '/Users/[a-z]+' | grep -vx /Users/you; then
  echo "clean: WRONG, a home of somebody is named" >&2
  exit 1
fi
echo "clean: ok, $version"
