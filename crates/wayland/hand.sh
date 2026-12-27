#!/usr/bin/env bash
# task hand: work the layer for Wayland, and the window that does the same, with a mouse and a keyboard
# on the desk of desk.sh, and check what comes of it. All it makes lies in out/hand: a photograph
# after each step, and what the program has written. Its last line is `hand: ok ...` or
# `hand: RED ...`, with all that is wrong before it.
set -uo pipefail

name=hand
. "$(dirname "$0")/desk.sh" jq mkfifo wl-copy wl-paste
. "$here/hands.sh"

# On an empty part of the page, far from any edge: 2520 400 320 240 in pixels.
drag() {
  mouse "to 1260 200" down "to 1300 230" "to 1390 300" "to 1420 320" up
}

begin() { # CASE
  start "$1" "$bin/nark-linux" "$page" 2 --out "$out/$way-$1.out.png" "${how[@]}"
}

wrote_nothing() {
  [ ! -e "$result.out.png" ] && [ ! -e "$result.out.json" ] || wrong "${result##*/} has written something"
}

# Two clicks and their words, with a mistake in each that is taken back, and a drag that is thrown away.
write_two() {
  local first second
  begin two
  photo 1-open
  click 915 552
  photo 2-clicked
  keys 'The café price: 5 €.' -M shift -k Return -m shift 'Is it rigth' -k BackSpace -k BackSpace 'ht?'
  photo 3-typed
  # The second Enter comes too soon to finish.
  keys -k Return -k Return
  stays "Enter twice at once" || return
  mouse "to 1400 600"
  photo 4-closed
  mouse "to 915 552"
  photo 5-hovered
  # Where the comment opens over its region.
  cmp -s <(part "$out/$way-4-closed.png" 600x80+1800+880) <(part "$out/$way-5-hovered.png" 600x80+1800+880) &&
    wrong "the pointer does not show the comment"
  click 400 286
  keys 'Wrong' -M ctrl z -m ctrl 'Put this first.' -M ctrl z -m ctrl -M ctrl -M shift z -m shift -m ctrl
  photo 6-second
  drag
  photo 7-dragged
  cmp -s <(part "$page" 240x160+2560+440) <(part "$out/$way-7-dragged.png" 240x160+2560+440) ||
    wrong "the region that was drawn does not show the page pixel for pixel"
  keys -k Return
  stays "Enter in a comment" || return
  keys -k BackSpace
  photo 8-two
  keys -k Return
  ends_with 0
  { read -r first; read -r second; } < "$out/clicks.txt"
  wrote "$first \"The café price: 5 €.\\nIs it right?\"" "$second \"Put this first.\""
}

# A drag, and then the button at the lower right: once for the comment, once for the picture.
by_button() {
  local from
  begin button
  drag
  keys 'By hand'
  click 1400 922
  stays "a click on the button in a comment" || return
  photo 9-by-button
  sleep 0.3
  mouse down
  from=$(date +%s%N)
  echo up >&3
  for _ in $(seq 400); do
    [ "$(colour)" = "$ground" ] && break
    sleep 0.01
  done
  note "$way: gone $((($(date +%s%N) - from) / 1000000)) ms after the button"
  ends_with 0
  note "$way: written at most $((($(date +%s%N) - from) / 1000000)) ms after the button"
  wrote '2520 400 320 240 "By hand"'
}

# Letters without a region are about the whole screen.
whole() {
  begin whole
  keys 'All of it' -k Return
  stays "Enter in the comment on the whole screen" || return
  sleep 0.3
  keys -k Return
  ends_with 0
  wrote '0 0 3200 2000 "All of it"'
}

escape() {
  local lines
  begin escape
  keys -k Escape
  ends_with 1
  wrote_nothing
  begin escape-late
  click 915 552
  lines=()
  for _ in $(seq 24); do lines+=('Never mind' -M shift -k Return -m shift); done
  keys "${lines[@]}" 'The end'
  photo 9-long
  # The field ends 16 points under the edge of the screen, and its words with it.
  cmp -s <(part "$out/$way-1-open.png" 600x28+1800+0) <(part "$out/$way-9-long.png" 600x28+1800+0) ||
    wrong "a long comment runs out of its field"
  stays "a click and a long comment" || return
  # The first one only asks, and whoever goes on writing is asked anew.
  keys -k Escape
  photo 10-asks
  stays "the first Esc" || return
  keys '.' -k Escape
  stays "Esc after another letter" || return
  keys -k Escape
  ends_with 1
  wrote_nothing
}

# In the words with the keys of any other text field: to and fro, choosing, cutting, pasting, and rows.
words() {
  begin words
  click 915 552
  keys 'The price' -k Home -k Right -k Right -k Right -k Right 'new ' \
    -M ctrl -M shift -k Right -m shift -m ctrl 'total'
  photo 11-inside
  # Two clicks for a word, and one before the first letter.
  mouse "to 985 474" down up down up
  keys 'sum'
  click 890 474
  keys 'Is '
  keys -M ctrl a -m ctrl
  photo 12-chosen
  keys -M ctrl x -m ctrl 'Now: ' -M ctrl v -m ctrl
  [ "$(wl-paste -n)" = 'Is The new sum' ] || wrong "the words that were cut are not on the clipboard"
  printf 'two\r\nlines' | wl-copy > /dev/null 2>&1
  keys -M shift -k Return -m shift -M ctrl v -m ctrl -k Up -k Home 'X' -k Down -k End '👍🏽' -k BackSpace '!'
  # A letter does not end where the cursor stood before the way up and down.
  keys -k Up -k End -M ctrl -k BackSpace -m ctrl 'tow'
  photo 13-rows
  keys -k Return
  stays "Enter after the words" || return
  sleep 0.3
  keys -k Return
  ends_with 0
  wrote "$(head -1 "$out/clicks.txt") \"Now: Is The new sum\\ntow\\nlines!\""
  # Without a region what is pasted is about the whole screen.
  begin pasted
  keys -M ctrl v -m ctrl -k Return
  sleep 0.3
  keys -k Return
  ends_with 0
  wrote '0 0 3200 2000 "two\nlines"'
}

# Whoever has finished less than three pictures here sees the keys named.
fresh() {
  rm -f "$XDG_STATE_HOME/nark/count.txt"
  begin fresh
  photo 14-fresh
  cmp -s <(part "$out/$way-1-open.png" 600x100+1300+1760) <(part "$out/$way-14-fresh.png" 600x100+1300+1760) &&
    wrong "nobody names the keys"
  click 915 552
  photo 15-empty
  keys -k Return
  sleep 0.3
  keys -k Return
  ends_with 0
  [ "$(cat "$XDG_STATE_HOME/nark/count.txt")" = 1 ] || wrong "the picture was not counted"
  echo 3 > "$XDG_STATE_HOME/nark/count.txt"
}

# How many pictures the program shows the desk while a comment flies that is closed with Enter. Later the
# keyboard of wtype goes, and that alone is painted, too.
pictures() { # CASE
  export WAYLAND_DEBUG=1
  begin "$1"
  unset WAYLAND_DEBUG
  click 915 552
  keys 'It flies'
  keys -k Return
  sleep 1
  count=$(awk -F '[]:[]' '{ now = $2 * 3600 + $3 * 60 + $4 }
    /wl_keyboard.*\.key\(.*, 1\)$/ { from = now; count = 0 }
    /wl_surface.*\.commit\(/ && now - from < 0.17 { count++ }
    END { print count + 0 }' "$result.log")
  keys -k Return
  ends_with 0
}

# A comment flies into its number, but not for somebody who has asked the desk for less motion.
moves() {
  local count
  pictures moves
  note "$way: $count pictures of a comment that flies"
  [ "$count" -ge 4 ] || wrong "the comment does not fly: $count pictures"
  bus_up /nowhere
  played_up less
  pictures moves-less
  bus_down
  note "$way: $count pictures with less motion"
  [ "$count" = 1 ] || wrong "it moves for somebody who wants less motion: $count pictures"
}

# Only a window can be closed by the desk, and then nothing is kept: that must be said.
closed() {
  begin closed
  note "$(swaymsg -t get_tree | jq -r '.. | objects | select(.app_id? == "nark")
    | "window: full screen mode \(.fullscreen_mode), \(.rect.width) by \(.rect.height)"')"
  swaymsg '[app_id="nark"] kill' > /dev/null
  ends_with 2
  wrote_nothing
  [ "$(wc -l < "$result.log")" = 1 ] || wrong "closed by the desk, it says: $(cat "$result.log")"
  note "window, closed by the desk: $(cat "$result.log")"
}

# What the eye would see of a difference between the two ways, step by step.
compare_ways() {
  local one other
  for one in "$out"/layer-[0-9]-*.png; do
    other=${one/layer-/window-}
    if cmp -s "$one" "$other"; then
      same=$((same + 1))
    else
      note "differs: ${one##*/layer-}, $(magick "$one" "$other" -alpha off -compose difference -composite -separate \
        -evaluate-sequence max -threshold 0 -format '%[fx:round(w*h*mean)]' info:) pixels"
    fi
    steps=$((steps + 1))
  done
}

echo "hand: the desk, $(date +%T)"
"$bin/examples/clicks" "$page" 2 915,552 400,286 > "$out/clicks.txt" || red "nobody knows what a click finds"
echo "the two clicks should find: $(paste -sd, "$out/clicks.txt")"
desk_up 2x 3200x2000 2
mouse_up 1600 1000
mkdir -p "$XDG_STATE_HOME/nark" && echo 3 > "$XDG_STATE_HOME/nark/count.txt"

for way in layer window; do
  seen=
  how=()
  [ "$way" = layer ] || how=(--window)
  write_two
  by_button
  whole
  escape
  words
  fresh
  note "$way: each time seen after$seen ms"
done
way=layer
moves
closed
same=0 steps=0
compare_ways
note "the window looks like the layer in $same of $steps photographs"
way=refused
refuses "no folder" "$bin/nark-linux" "$page" 2 --out "$out/nowhere/x.png"
refuses "no desk" env -u WAYLAND_DISPLAY "$bin/nark-linux" "$page" 2 --out "$out/x.png"
refuses "no picture" "$bin/nark-linux" "$here/hand.sh" 2 --out "$out/x.png"
mouse_down
desk_down

verdict
echo "hand: ok, two clicks, a drag, the button, the whole screen, Esc, and the keys in the words, in a layer and in a window, each with the right regions and words; both look the same in $same of $steps photographs; $(date +%T)"
