#!/usr/bin/env bash
# Put target/Nark.ready into /Applications as Nark.app and open it (`task install`). The version
# before stays in Nark's own folder. While Nark is up over the screen or a letter is on its way,
# nothing is changed. It builds and signs nothing and needs no password, only an account that may
# write to /Applications. NARK_INTO names another folder: the app is then only put there, not
# opened, and what macOS allows is left alone.
set -euo pipefail

root=$(CDPATH="" cd "$(dirname "$0")/.." && pwd)
id=studio.smitner.nark
new="$root/target/Nark.ready"
home="$HOME/Library/Application Support/Nark"
# Without ".app", so that macOS does not offer it as a second Nark.
before="$home/version-before"

no() {
  echo "install: $1; nothing is changed" >&2
  exit 1
}

into=$(cd "${NARK_INTO:-/Applications}" 2> /dev/null && pwd -P) || no "there is no folder ${NARK_INTO:-/Applications}"
[ -w "$into" ] || no "this account may not write to $into; NARK_INTO names another folder"
place=$into/Nark.app
beside=$into/.Nark.new
# The version kept from /Applications is never replaced by one from another folder.
[ "$into" = /Applications ] || before=$into/version-before

sound() {
  /usr/bin/codesign --verify --strict "$1" 2> /dev/null &&
    [ "$(/usr/bin/plutil -extract CFBundleIdentifier raw "$1/Contents/Info.plist")" = "$id" ]
}

# Every running Nark by its whole path, never by a mere name.
running() {
  /bin/ps -axo pid=,comm= | while read -r pid path; do
    if [ "$path" = "$place/Contents/MacOS/nark" ]; then echo "$pid"; fi
  done
}

# Every other Nark that macOS knows, from Spotlight and from the list of apps it opens. It may
# open one of those instead, and that one has no permission.
others() {
  local list=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
  {
    /usr/bin/mdfind "kMDItemCFBundleIdentifier == '$id'" || true
    "$list" -dump 2> /dev/null | /usr/bin/awk -v id="$id" '
      /^path:/ { path = $0; sub(/^path: */, "", path); sub(/ \(0x[0-9a-f]+\)$/, "", path) }
      /^identifier:/ && $2 == id { print path }' || true
  } | sort -u | while read -r path; do
    if [ -d "$path" ] && [ "$path" != "$place" ]; then echo "$path"; fi
  done
}

[ -d "$new" ] || no "there is no $new; scripts/setup.sh makes it"
sound "$new" || no "the signature of $new is not in order"
if [ -e "$place" ] && ! sound "$place"; then
  no "$place is not Nark, or it is damaged"
fi

if [ -e "$before" ] && ! sound "$before"; then
  no "$before is not Nark, or it is damaged; move it away, the version before is kept there"
fi

moved=
# Whatever ends this, a Nark is in its place afterwards.
leave() {
  if [ -n "$moved" ] && [ ! -e "$place" ]; then
    mv "$before" "$place" && echo "install: the version before is back in its place; open it again" >&2
  fi
  rm -rf "${beside:?}"
}
trap leave EXIT
rm -rf "${beside:?}"
/usr/bin/ditto "$new" "$beside"
sound "$beside" || no "the copy is damaged"

pids=$(running)
for pid in $pids; do
  # Each Nark says there whether it is busy; one that says nothing may be.
  case "$(cat "$home/state" 2> /dev/null || true)" in
    "$pid idle") ;;
    "$pid busy") no "Nark is up over the screen, or a letter is on its way" ;;
    *) no "a Nark that runs does not say whether it is busy; quit it from its menu" ;;
  esac
done
for pid in $pids; do
  kill "$pid" 2> /dev/null || true
done
for _ in $(seq 1 50); do
  [ -z "$(running)" ] && break
  sleep 0.1
done
[ -z "$(running)" ] || no "Nark does not end"

if [ -e "$place" ]; then
  mkdir -p "${before%/*}"
  rm -rf "${before:?}"
  # Said beforehand: a signal may come right after the move.
  moved=1
  if ! mv "$place" "$before"; then
    echo "install: $place could not be moved, so it is still the old one; it was ended, open it again" >&2
    exit 1
  fi
fi
if ! mv "$beside" "$place"; then
  echo "install: the new version could not be put into its place" >&2
  exit 1
fi

if [ -n "${NARK_INTO:-}" ]; then
  echo "install: ok, $("$place/Contents/MacOS/nark" --version) is in $place, and not opened"
  exit 0
fi

# To macOS each build that is signed ad hoc is a new app, but the switch in System Settings stays
# on for the old one and does nothing. With a certificate the permission carries over.
about=$(/usr/bin/codesign -dvvv "$place" 2>&1)
hash=$(sed -n 's/^CDHash=//p' <<< "$about")
if grep -q '^Signature=adhoc' <<< "$about" &&
  [ "$hash" != "$(cat "$home/asked-for" 2> /dev/null || true)" ]; then
  # It fails where macOS has never heard of Nark, and then there is nothing to take away.
  /usr/bin/tccutil reset ScreenCapture "$id" > /dev/null 2>&1 || true
  mkdir -p "$home"
  # Its window then begins with "Let macOS ask", not with a switch that is gone.
  rm -f "$home/asked"
  echo "$hash" > "$home/asked-for"
  echo "install: macOS will ask whether Nark may record the screen"
fi
/usr/bin/open "$place"
echo "install: ok, $("$place/Contents/MacOS/nark" --version) is in $place"

more=$(others)
if [ -n "$more" ]; then
  echo "install: BUT macOS knows another Nark and may open that one instead. Take \".app\" off its name or delete it:" >&2
  echo "$more" >&2
fi
