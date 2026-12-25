#!/usr/bin/env bash
# Put target/debug/nark into "target/Nark.ready" and sign it: with the certificate of the Nark that is
# installed, so that macOS keeps its permission, or the one scripts/cert.sh made, or the one IDENTITY
# names (IDENTITY=- is ad hoc); else ad hoc, and macOS then takes every build for another app and asks
# again. This script makes no certificate and opens nothing. It needs macOS 14 and Apple's command
# line tools.
set -euo pipefail

root=$(CDPATH="" cd "$(dirname "$0")/.." && pwd)

# The certificate of the Nark that is installed, by the number codesign and the keychain give it. macOS
# goes by the certificate as well, and its name could stand on anybody's.
installed() {
  local app=${NARK_INTO:-/Applications}/Nark.app number="" dir
  /usr/bin/codesign --verify --strict "$app" 2> /dev/null || return 0
  dir=$(mktemp -d)
  # The first of a chain is the certificate itself; an ad hoc signature has none.
  /usr/bin/codesign -d --extract-certificates="$dir/c" "$app" 2> /dev/null || true
  if [ -e "$dir/c0" ]; then number=$(/usr/bin/shasum "$dir/c0" | tr a-f A-F); fi
  rm -rf "${dir:?}"
  echo "${number%% *}"
}

identity=${IDENTITY:-}
if [ -z "$identity" ]; then
  before=$(installed)
  there=$(/usr/bin/security find-identity -v -p codesigning) || there=
  if [ -n "$before" ] && grep -qF " $before \"" <<< "$there"; then
    identity=$before
  else
    ours=$(sed -n 's/^ *[0-9]*) \([0-9A-F]\{40\}\) "Nark Local Signing"$/\1/p' <<< "$there")
    identity=${ours%%$'\n'*}
    identity=${identity:--}
    if [ -n "$before" ]; then
      echo "bundle: the Nark you have is signed with a certificate that is not in your keychain. Once this one is installed, macOS asks for the screen again." >&2
    fi
  fi
fi
id=studio.smitner.nark
# Without ".app" macOS does not take it for a second Nark and open it in place of the installed
# one. Only scripts/install.sh gives it that name.
app="$root/target/Nark.ready"
# It is built and signed beside its place, so that nobody who installs it finds half an app.
beside="$root/target/.Nark.new"
old="$root/target/.Nark.old"
in="$beside/Contents"
binary="$root/target/debug/nark"

if [ ! -x "$binary" ]; then
  echo "bundle: not built yet, run: $root/scripts/build.sh" >&2
  exit 1
fi
# The app carries the name of the commit, so the binary has to be of just these sources.
newer=$(/usr/bin/find "$root/crates" "$root/Cargo.toml" "$root/Cargo.lock" -type f -newer "$binary" | head -n 1)
if [ -n "$newer" ]; then
  echo "bundle: ${newer#"$root"/} is newer than what is built, run: $root/scripts/build.sh" >&2
  exit 1
fi
if /usr/bin/pgrep -f "$app/Contents/MacOS/nark" > /dev/null; then
  echo "bundle: Nark is running; quit it first" >&2
  exit 1
fi
free() {
  if /bin/ps -axo command= |
    /usr/bin/grep -E "^([^ ]*/)?(bash|sh|zsh) ([^-].*/)?scripts/(cert|install)\.sh( |$)|^([^ ]*/)?codesign " > /dev/null; then
    echo "bundle: something is being signed or installed now; try again after it" >&2
    exit 1
  fi
}
free

rm -rf "${beside:?}" "${old:?}"
mkdir -p "$in/MacOS" "$in/Resources"
cp "$binary" "$in/MacOS/nark"
/usr/bin/strip -x "$in/MacOS/nark" 2> /dev/null || true
# The system's own library in place of the one in the Nix store, which may be collected.
iconv=$(/usr/bin/otool -L "$in/MacOS/nark" | awk '/\/nix\/store\/.*libiconv/ { print $1 }')
if [ -n "$iconv" ]; then
  /usr/bin/install_name_tool -change "$iconv" /usr/lib/libiconv.2.dylib "$in/MacOS/nark" 2> /dev/null
fi
if /usr/bin/otool -L "$in/MacOS/nark" | grep -q /nix/store/; then
  echo "bundle: the binary still needs a library from the Nix store" >&2
  exit 1
fi
cp "$root/crates/marks/font/LICENSE-Inter.txt" "$in/Resources/LICENSE-Inter.txt"
cp "$root/crates/marks/font/OFL.txt" "$in/Resources/LICENSE-WorkSans.txt"
cp "$root/LICENSE" "$in/Resources/LICENSE.txt"

# The icon, in the sizes macOS draws it at.
icons=$(mktemp -d)
trap 'rm -rf "${icons:?}" "${beside:?}"' EXIT
mkdir "$icons/nark.iconset"
for size in 16 32 128 256 512; do
  for scale in 1 2; do
    suffix=$([ "$scale" = 2 ] && echo "@2x" || true)
    /usr/bin/sips -s format png -z $((size * scale)) $((size * scale)) \
      "$root/crates/nark/icon/app.svg" \
      --out "$icons/nark.iconset/icon_${size}x${size}${suffix}.png" > /dev/null
  done
done
/usr/bin/iconutil -c icns -o "$in/Resources/nark.icns" "$icons/nark.iconset"

cp "$root/scripts/Info.plist" "$in/Info.plist"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/crates/nark/Cargo.toml" | head -n 1)
/usr/bin/plutil -insert CFBundleShortVersionString -string "$version" "$in/Info.plist"
/usr/bin/plutil -insert CFBundleVersion -string "$version" "$in/Info.plist"
# A copy without its history, such as an archive, has no commit to name.
if ! commit=$(git -C "$root" rev-parse --short HEAD 2> /dev/null); then
  commit="no commit"
elif [ -n "$(git -C "$root" status --porcelain)" ]; then
  commit="$commit-dirty"
fi
/usr/bin/plutil -insert BuiltFromCommit -string "$commit" "$in/Info.plist"

# With the hardened runtime no other program can start Nark with a library of its own in it, and see
# the screen with its permission.
/usr/bin/codesign --force --options runtime --sign "$identity" --identifier "$id" "$beside"
/usr/bin/codesign --verify --strict "$beside"

free
if [ -e "$app" ]; then
  mv "$app" "$old"
fi
if ! mv "$beside" "$app"; then
  [ ! -e "$old" ] || mv "$old" "$app"
  echo "bundle: the new app could not be put into its place" >&2
  exit 1
fi
rm -rf "${old:?}"
signer=$(/usr/bin/codesign -dvv "$app" 2>&1 | sed -n 's/^Authority=//p')
signer=${signer%%$'\n'*}
if [ -n "$signer" ]; then signer="\"$signer\""; fi
echo "bundle: ok $version $commit signed=${signer:-ad-hoc} $app"
