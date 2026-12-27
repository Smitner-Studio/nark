#!/usr/bin/env bash
# task spans: how long a person waits for nark-linux, 30 times over, on the desk of desk.sh, which is not a
# real screen and draws in software; NARK_GPU=1 lets the program have the graphics card. A click, a word,
# and the picture goes to a made-up agent. `shown` is from the key to the layer, `caught` how much of it
# the desk needs for the picture; from the last Enter on, `drawn`, `copied` and `sent`. Beside it grim and
# wl-copy alone, which is what the desk itself can do. The limits are the arguments, as shown=100.
# Its last line is `spans: ok ...` or `spans: RED ...`; all it makes lies in out/spans.
set -uo pipefail

name=spans
# desk.sh begins this script once more in the shell of Nix, without arguments.
export NARK_LIMITS=${NARK_LIMITS-$*}
. "$(dirname "$0")/desk.sh" dbus-daemon jq mkfifo pipewire wl-copy
. "$here/hands.sh"
unset DBUS_SESSION_BUS_ADDRESS
[ -z "${NARK_GPU:-}" ] || unset VK_DRIVER_FILES

mkdir -p "$XDG_CONFIG_HOME/nark"
echo '{"agent": "Robin", "send": ["/bin/sh", "-c", "cat > /dev/null", "sh", "{picture.png}"]}' \
  > "$XDG_CONFIG_HOME/nark/agents.json"
way=spans seen=
desk_up spans 3200x2000 2 "$page fill"
mouse_up 1600 1000
bus_up /nowhere
played_up
for _ in $(seq "${TIMES:-30}"); do
  ground=$(colour)
  NARK_KEY_AT=$(date +%s%N) "$bin/nark-linux" 2>> "$out/spans.log" &
  app=$!
  for _ in $(seq 400); do
    [ "$(colour)" = "$ground" ] || break
    sleep 0.01
  done
  sleep 0.5
  click 915 552
  keys 'Too small.' -k Return -s 600 -k Return
  ends_with 0
  from=$(date +%s%N)
  grim -g "840,532 150x40" - | wl-copy --type image/png
  echo "span grim+wl-copy $((($(date +%s%N) - from) / 1000000)).0 ms" >> "$out/spans.log"
done
mouse_down
bus_down
desk_down
[ ${#wrong[@]} -eq 0 ] || red "${wrong[*]}"
read -ra limits <<< "$NARK_LIMITS"
"$root/scripts/spans.sh" "$out/spans.log" "${limits[@]}"
