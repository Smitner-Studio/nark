#!/usr/bin/env bash
# task still: build the layer for Wayland and photograph it on the desk of desk.sh. All it makes lies
# in out/still. Its last line is `still: ok ...` or `still: RED ...`.
set -uo pipefail

name=still
. "$(dirname "$0")/desk.sh"

magick "$page" -filter box -resize 50% -depth 8 "PNG24:$out/page-1x.png" || red "the page has no smaller copy"

# The middle of the first region, untouched: PICTURE SCALE.
bright() {
  magick "$1" -alpha off -crop "$((712 * $2))x$((36 * $2))+$((46 * $2))+$((388 * $2))" +repage -depth 8 ppm:-
}

# From the start of the program to a picture on the screen, and the memory it took.
measure() { # NAME PAGE SCALE
  local ground from ms
  ground=$(colour)
  from=$(date +%s%N)
  "$bin/nark-linux" "$2" "$3" > "$out/$1.start.log" 2>&1 &
  app=$!
  for _ in $(seq 400); do
    [ "$(colour)" = "$ground" ] || break
    sleep 0.01
  done
  ms=$((($(date +%s%N) - from) / 1000000))
  sleep 2
  kill -0 "$app" 2> /dev/null || { cat "$out/$1.start.log"; red "the layer went away by itself"; }
  echo "$1: seen after $ms ms; $(awk '/^(VmHWM|RssAnon)/ { printf "%s %d MB; ", $1, $2 / 1024 }' "/proc/$app/status")" |
    tee -a "$out/measured.txt"
  ended "$app"
}

keys=0
still() { # NAME PAGE SCALE [--shown]
  local shot=$1 page=$2 scale=$3
  shift 3
  WAYLAND_DEBUG=1 "$bin/nark-linux" "$page" "$scale" "$@" > "$out/$shot.log" 2>&1 &
  app=$!
  sleep 4
  # It types nothing into the still, which does not listen. The log shows who got the key.
  wtype -s 500 a -s 200 2> "$out/$shot.wtype.log"
  kill -0 "$app" 2> /dev/null || { tail -40 "$out/$shot.log"; red "the layer went away by itself"; }
  grim "$out/$shot.png" || red "$shot cannot be photographed"
  ended "$app"
  app=''
  grep -Eq 'wl_keyboard[#@][0-9]+\.key\(' "$out/$shot.log" && keys=$((keys + 1))
  cmp -s <(bright "$page" "$scale") <(bright "$out/$shot.png" "$scale") ||
    red "$shot: the first region does not show the page pixel for pixel"
}

echo "still: pictures, $(date +%T)"
desk_up 2x 3200x2000 2
for _ in 1 2 3; do measure 2x "$page" 2; done
still written-2x "$page" 2
still shown-2x "$page" 2 --shown
desk_down
desk_up 1x 1600x1000 1
measure 1x "$out/page-1x.png" 1
still written-1x "$out/page-1x.png" 1
desk_down

check_code
echo "still: ok, 3 pictures in out/still, the page pixel for pixel in each; got the key: $keys of 3; formatted: $format; clippy: $clippy; $(date +%T)"
