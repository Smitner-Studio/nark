#!/usr/bin/env bash
# task whole: from the screen to the clipboard, as a key of the desk would start it, on the desk of
# desk.sh with a made-up page as its ground. All it makes lies in out/whole. Its last line is
# `whole: ok ...` or `whole: RED ...`, with all that is wrong before it.
#
# A real portal asks a person the first time, and there is none here. So examples/portal.rs plays it
# for all that comes after the question; of the real one is tried only that it comes up and asks.
# The agents are scripts that keep what they get, and examples/notices.rs shows the notices.
set -uo pipefail

name=whole
. "$(dirname "$0")/desk.sh" dbus-daemon diff find jq mkfifo pipewire wl-copy wl-paste
. "$here/hands.sh"
unset DBUS_SESSION_BUS_ADDRESS

echo "$name: tests, $(date +%T)"
cargo test --release --bin nark-linux > "$out/test.log" 2>&1 ||
  { grep -E '^error|FAILED|panicked' -A 6 "$out/test.log" | head -60; red "a test fails, see out/$name/test.log"; }

# Every picture younger than the mark where a program of the walk can put one, but for our photographs.
left_behind() {
  find "$(dirname "$run")" /tmp /var/tmp /dev/shm -xdev \( -path "$out" -o -path "$root/target" \) -prune \
    -o -type f -user "$(id -u)" -newer "$run/mark" -size +1k -print 2> /dev/null | sort -u |
    while read -r file; do
      [ "$(head -c 4 "$file" 2> /dev/null | od -An -tx1 | tr -d ' \n')" = 89504e47 ] && echo "$file"
    done
}

nothing_left() {
  local left
  left=$(left_behind)
  [ -z "$left" ] || wrong "${result##*/} leaves pictures behind: $left"
}

# Something else is on the clipboard, and whatever is written from now on is ours.
before() {
  printf before | wl-copy > /dev/null 2>&1
  touch "$run/mark"
  sleep 0.1
}

still_before() {
  [ "$(wl-paste --no-newline 2> /dev/null)" = before ] || wrong "${result##*/} has changed the clipboard"
}

pixels() {
  magick "$1" -alpha off -depth 8 ppm:-
}

# The place on the desk where the work is: how far to the right, and which part of a picture of all.
off=0 cut=
shoot() { # FILE
  grim "$1" && { [ -z "$cut" ] || magick "$1" -crop "$cut" +repage "$1"; }
}

# The one click of a story, on the button of the page, and its words.
word() {
  click "$((x + off))" "$y"
  keys 'Too small.'
}

finish_with() { # CODE
  keys -k Return
  stays "Enter in the comment" || return
  keys -k Return
  ends_with "$1"
}

finish() {
  finish_with 0
}

# From the screen to somebody who pastes, and then the same page out of a file, whose picture and
# data say what it should have been: SCALE X Y, the place in points.
story() {
  local scale=$1 x=$2 y=$3 page=$out/$way-0-page.png pasted=$out/$way-pasted.png expected here_x here_y wide high
  shoot "$page" || wrong "the desk cannot be photographed"
  expected=$("$bin/examples/clicks" "$page" "$scale" "$x,$y")
  # The picture says the minute, so both are begun in the same one.
  until [ "$((10#$(date +%S)))" -lt 30 ]; do sleep 1; done
  bare_part=$(awk '{ print $3 "x" $4 "+" $1 "+" $2 }' <<< "$expected")
  before
  start story "$bin/nark-linux" "${how[@]}"
  photo 1-open
  word
  photo 2-word
  finish
  nothing_left
  [ "$(wl-paste --list-types 2>&1)" = image/png ] || wrong "on the clipboard is: $(wl-paste --list-types 2>&1)"
  wl-paste --type image/png > "$pasted" 2>> "$out/paste.log" || wrong "nobody can paste the picture"

  start file "$bin/nark-linux" "$page" "$scale" --out "$out/$way-file.out.png" "${how[@]}"
  word
  finish
  wrote "$expected \"Too small.\""
  cmp -s <(pixels "$pasted") <(pixels "$result.out.png") || wrong "what is pasted is not the picture of this page"
  # Inside of its frame the region is untouched, but for its number at the left, if it is large enough.
  read -r here_x here_y wide high <<< "$expected"
  read -r x y <<< "$(jq -r '.regions[0] | "\(.x) \(.y)"' "$result.out.json")"
  x=$((x + wide / 2)) here_x=$((here_x + wide / 2))
  wide=$((wide / 2 - 20)) high=$((high - 40))
  cmp -s <(part "$pasted" "${wide}x$high+$x+$((y + 20))") \
    <(part "$page" "${wide}x$high+$here_x+$((here_y + 20))") ||
    wrong "the region that is pasted does not show the page pixel for pixel"
}

escape() {
  before
  start escape "$bin/nark-linux" "${how[@]}"
  keys -k Escape
  ends_with 1
  still_before
  nothing_left
  start escape-late "$bin/nark-linux" "${how[@]}"
  word
  # With words there the first one only asks.
  keys -k Escape
  stays "the first Esc" || return
  keys -k Escape
  ends_with 1
  has_bare
  nothing_left
}

# What was marked is copied when the mouse is let go, and without the words that came after it.
has_bare() {
  cmp -s <(wl-paste --type image/png 2> /dev/null | magick png:- -alpha off -depth 8 ppm:-) \
    <(part "$page" "$bare_part") || wrong "${result##*/} has not copied what was marked, bare"
}

# Nobody has pressed a key yet, and whoever goes away then has it all the same.
at_once() {
  local from
  before
  start at-once "$bin/nark-linux" "${how[@]}"
  mouse "to $x $y" down
  from=$(date +%s%N)
  echo up >&3
  for _ in $(seq 100); do
    [ "$(wl-paste --list-types 2> /dev/null)" = image/png ] && break
    sleep 0.01
  done
  note "$way: copied $((($(date +%s%N) - from) / 1000000)) ms after the mouse was let go"
  has_bare
  stays "the mouse is let go" || return
  keys -k Escape
  ends_with 1
  has_bare
  nothing_left
}

# Shift, held as the mouse is let go, is copied and gone; and whoever pastes a picture means the program below.
goes() {
  local shift
  before
  start shift "$bin/nark-linux" "${how[@]}"
  mouse "to $x $y" down
  wtype -M shift -s 1500 -m shift 2>> "$out/wtype.log" &
  shift=$!
  sleep 0.7
  mouse up
  ends_with 0
  has_bare
  wait "$shift"
  before
  start paste "$bin/nark-linux" "${how[@]}"
  click "$x" "$y"
  keys -M ctrl -k v -m ctrl
  ends_with 1
  has_bare
  nothing_left
}

# Whoever asks for a file of each picture gets just what is on the clipboard, and for this person alone.
keeps() {
  local folder=$run/$way-kept file
  rm -rf "${folder:?}" && mkdir "$folder"
  before
  start keep-bare "$bin/nark-linux" "${how[@]}" --keep "$folder"
  click "$x" "$y"
  keys -k Escape
  ends_with 1
  has_bare
  start keep-words "$bin/nark-linux" "${how[@]}" --keep "$folder"
  word
  finish
  [ "$(find "$folder" -name '*-nark.png' -perm 600 | wc -l)" = 2 ] || wrong "kept are: $(ls -l "$folder")"
  file=$(find "$folder" -name '*-nark.png' | sort | head -1)
  cmp -s <(pixels "$file") <(part "$page" "$bare_part") || wrong "the first that is kept is not what was marked"
  file=$(find "$folder" -name '*-nark.png' | sort | tail -1)
  cmp -s "$file" <(wl-paste --type image/png) || wrong "the last that is kept is not what is on the clipboard"
}

# The key once more while the layer is up, and nobody has made a picture. The next story is a key after that.
again() {
  local said code
  before
  start again "$bin/nark-linux" "${how[@]}"
  word
  # The first one asks, for there are words.
  for _ in asks goes; do
    stays "the words" || return
    said=$(timeout 5 "$bin/nark-linux" "${how[@]}" 2>&1)
    code=$?
    [ "$code" = 1 ] || wrong "the key once more ends with $code and not with 1: $said"
  done
  ends_with 1
  has_bare
  start again-wordless "$bin/nark-linux" "${how[@]}"
  click "$x" "$y"
  "$bin/nark-linux" "${how[@]}"
  ends_with 1
  has_bare
  nothing_left
}

# A desk that takes its time, or never answers: the key once more ends the wait and says so, the key works
# again, and the picture that comes after all does not stay anywhere.
slow() {
  local first code
  played_up slow
  before
  timeout 20 "$bin/nark-linux" > "$out/slow.log" 2>&1 &
  first=$!
  for _ in $(seq 100); do
    grep -q '^asked$' "$out/portal.log" && break
    sleep 0.1
  done
  "$bin/nark-linux"
  code=$?
  [ "$code" = 1 ] || wrong "the key once more ends with $code and not with 1"
  for _ in $(seq 10); do
    [ -s "$out/slow.log" ] && break
    sleep 0.1
  done
  kill -0 "$first" 2> /dev/null || wrong "nobody waits for the picture that is still to come"
  [ ! -e "$XDG_RUNTIME_DIR/nark" ] || wrong "while the desk does not answer the key is dead"
  note "a desk that does not answer: $(cat "$out/slow.log")"
  wait "$first"
  code=$?
  [ "$code" = 2 ] && grep -q 'had not yet answered' "$out/slow.log" || wrong "a slow desk: code $code"
  result=$out/slow
  nothing_left
  still_before
  ended "$played"
}

# If the clipboard does not take it, the picture is not lost.
broken() {
  local kept
  mkdir -p "$run/broken"
  printf '#!%s\n[ "$1" = --version ]\n' "$(command -v bash)" > "$run/broken/wl-copy"
  chmod +x "$run/broken/wl-copy"
  before
  start broken env PATH="$run/broken:$PATH" "$bin/nark-linux"
  word
  keys -k Return
  stays "Enter in the comment" || return
  keys -k Return
  ends_with 2
  still_before
  kept=$(sed -n 's/.*the picture is //p' "$result.log")
  [ "$(magick identify -format %m "$kept" 2> /dev/null)" = PNG ] || wrong "the picture is lost: $(cat "$result.log")"
  [ "$(stat -c %a "$kept" 2> /dev/null)" = 600 ] || wrong "others may read $kept"
  note "without a clipboard: $(cat "$result.log")"
  [ -z "$kept" ] || rm -f "${kept:?}"
  nothing_left
}

# Letters that our own font does not have. Whether they are drawn, the tests say; this is the whole way.
scripts() {
  local words='Привет, 日本 🎉'
  start words "$bin/nark-linux" "$page" 2 --out "$out/$way-words.out.png"
  click "$x" "$y"
  keys "$words"
  photo 1-open
  finish
  [ "$(jq -r '.regions[0].text' "$result.out.json" 2>> "$result.log")" = "$words" ] ||
    wrong "of $words this is written: $(jq -c '.regions[0].text' "$result.out.json" 2>&1)"
}

# What agents.json says: FILTER, for jq, with $sh, and $keeps, which keeps a letter in the folder that
# is its first word and prints a number for it.
agents() {
  local keeps=$run/keeps.sh
  printf '%s\n' 'cat > "$1/letter.txt"' 'cp "$2" "$1/picture.png"' 'cp "$3" "$1/marks.json"' \
    'echo "${4:-}" > "$1/to.txt"' 'echo 7' > "$keeps"
  mkdir -p "$XDG_CONFIG_HOME/nark"
  jq -n --arg sh "$(command -v bash)" --arg keeps "$keeps" --arg at "$run/robin" "$1" \
    > "$XDG_CONFIG_HOME/nark/agents.json" || wrong "there is no such agents.json: $1"
  # Who was told last is known for the words of an entry. With others nobody would be offered.
  rm -rf "${run:?}/robin" "$XDG_STATE_HOME/nark/last-sent.json"
  mkdir -p "$run/robin"
}

notices_up() {
  "$bin/examples/notices" > "$out/notices.log" 2>&1 &
  others+=("$!")
  for _ in $(seq 50); do
    grep -q ready "$out/notices.log" && return
    sleep 0.1
  done
  red "nobody shows notices, see out/whole/notices.log"
}

# The notices since the last question, each with the number it takes the place of.
heard=1
said() { # LINE...
  local all
  all=$(tail -n "+$((heard + 1))" "$out/notices.log")
  heard=$(wc -l < "$out/notices.log")
  [ "$all" = "$(printf '%s\n' "$@")" ] || wrong "the notices are: $all"
}

layer_goes() {
  for _ in $(seq 60); do
    [ "$(colour)" = "$ground" ] && return
    sleep 0.05
  done
  wrong "the layer stays while a letter is on its way"
}

# Robin gets the words, the bare picture and where in it they point, and the clipboard has the other.
got_it() {
  local place
  grep -qF '"Too small."' "$run/robin/letter.txt" || wrong "the letter is: $(cat "$run/robin/letter.txt" 2>&1)"
  place=$(jq -r '.screen.scale as $s | "\(.picture.width)x\(.picture.height)+\(.crop.x * $s | round)+\(.crop.y * $s | round)"' \
    "$run/robin/marks.json" 2>> "$result.log")
  cmp -s <(pixels "$run/robin/picture.png") <(part "$page" "$place") ||
    wrong "the picture in the letter is not the part $place of the page"
  [ "$(wl-paste --list-types 2>&1)" = image/png ] || wrong "beside the letter nothing is on the clipboard"
}

telling() {
  local last old=$XDG_STATE_HOME/nark/sent/letter-1
  notices_up
  # Nobody to tell: then the words promise nobody, either. What was told more than a week ago goes all the same.
  (umask 077 && mkdir -p "$old" "$XDG_STATE_HOME/nark/sent/letter-2")
  touch -d '8 days ago' "$old"
  before
  start nobody "$bin/nark-linux"
  word
  keys -k Return
  photo nobody
  keys -k Return
  ends_with 0
  said '0 Nark, Nark: Copied as one picture'
  [ ! -e "$old" ] && [ -e "$XDG_STATE_HOME/nark/sent/letter-2" ] ||
    wrong "of the letters of a week ago and of today are there: $(ls "$XDG_STATE_HOME/nark/sent")"

  # One agent, and it reads the letter a moment later.
  agents '{agent: "Robin", send: [$sh, $keeps, $at, "{picture.png}", "{marks.json}"],
    opened: [$sh, "-c", "[ -e \"$0/read-$1\" ]", $at, "{letter}"]}'
  before
  start told "$bin/nark-linux"
  word
  keys -k Return
  photo told
  stays "Enter in the comment" || return
  keys -k Return
  layer_goes
  sleep 3
  stays "a letter that nobody has read" || return
  [ ! -e "$XDG_RUNTIME_DIR/nark" ] || wrong "while a letter is on its way the key takes no new picture"
  touch "$run/robin/read-7"
  ends_with 0
  # The first notice was that of the story before.
  said '0 Nark, Nark: Told Robin, and copied as picture' '2 Nark, Nark: Robin has read it'
  got_it

  # Two, and Tab chooses.
  agents '{ask: [$sh, "-c", "echo \u0027[{\"name\":\"anna\",\"ref\":\"1\",\"host\":\"here\"},{\"name\":\"bert\",\"ref\":\"2\",\"host\":\"here\"}]\u0027"],
    here: ["here"], send: [$sh, $keeps, $at, "{picture.png}", "{marks.json}", "{to}"]}'
  before
  start chosen "$bin/nark-linux"
  word
  keys -k Return
  keys -k Tab
  photo names
  keys be
  photo names-be
  keys -k Return
  photo chosen
  stays "a name is chosen" || return
  keys -k Return
  ends_with 0
  [ "$(cat "$run/robin/to.txt" 2>&1)" = 'bert [2]' ] || wrong "it went to $(cat "$run/robin/to.txt" 2>&1)"
  said '0 Nark, Nark: Told bert, and copied as picture'
  got_it

  # One who refuses says why, and the picture is on the clipboard all the same.
  agents '{agent: "Robin", send: [$sh, "-c", "echo the line is busy >&2; exit 1"]}'
  before
  start refused "$bin/nark-linux"
  word
  finish_with 2
  said '0 Nark, Nark: Robin was not told: the line is busy.'
  [ "$(wl-paste --list-types 2>&1)" = image/png ] || wrong "after a refusal nothing is on the clipboard"

  # And if the clipboard fails as well, the notice says where the picture is, told or not.
  local is_told kept
  for is_told in 'cat > /dev/null' 'echo the line is busy >&2; exit 1'; do
    agents "{agent: \"Robin\", send: [\$sh, \"-c\", \"$is_told\"]}"
    start lost env PATH="$run/broken:$PATH" "$bin/nark-linux"
    word
    finish_with 2
    last=$(tail -1 "$out/notices.log")
    note "neither copied nor lost: $last"
    kept=${last##*the picture is }
    [[ $last = *Robin* ]] && [ "$(magick identify -format %m "$kept" 2> /dev/null)" = PNG ] ||
      wrong "no notice says where the picture is, but: $last"
    [ ! -f "$kept" ] || rm -f "$kept"
  done
  heard=$(wc -l < "$out/notices.log")

  # A file with a mistake is said before anybody writes anything.
  echo '{"agent": "Robin"' > "$XDG_CONFIG_HOME/nark/agents.json"
  refuses "a mistake in agents.json" "$bin/nark-linux"
  last=$(tail -1 "$out/notices.log")
  [[ $last = *agents.json:* ]] || wrong "no notice says what is wrong with agents.json, but: $last"
  heard=$(wc -l < "$out/notices.log")

  # What was meant for them is kept for this person alone, and nothing else is left.
  [ -z "$(find "$XDG_STATE_HOME/nark" -perm /077 2>&1)" ] || wrong "others may read the letters that are kept"
  rm -rf "${XDG_CONFIG_HOME:?}/nark" "${XDG_STATE_HOME:?}/nark" "${run:?}/robin"
  nothing_left
}

# A second screen at the right, half as sharp, and the work is there.
two_screens() {
  local first second
  first=$(swaymsg -t get_outputs | jq -r '.[0].name')
  # Sway puts a screen without a place to the right of those that have one.
  swaymsg "output $first position 0 0" > /dev/null
  swaymsg create_output > /dev/null
  sleep 1
  second=$(swaymsg -t get_outputs | jq -r --arg first "$first" '.[].name | select(. != $first)')
  swaymsg "output $second mode --custom 1600x1000@60Hz scale 1 position 1600 0" > /dev/null
  swaymsg "output $second bg $page fill" > /dev/null
  swaymsg "focus output $second" > /dev/null
  sleep 2
  mouse_down
  mouse_up 3200 1000
  off=1600 spot=2000,400 cut=3200x2000+3200+0
  story 2 915 552
  off=0 spot=400,400 cut=
  mouse_down
  swaymsg "output $second unplug" > /dev/null
  sleep 1
  mouse_up 1600 1000
}

window_of() { # APP_ID, a pattern
  swaymsg -t get_tree | jq -r --arg app "$1" '[.. | objects | select(.app_id? // "" | test($app))][0]
    | select(. != null) | "\(.app_id) \"\(.name)\", full screen mode \(.fullscreen_mode)"'
}

# Through the door of examples/bare.rs there are no layers, and only who has the keyboard may copy.
bare() {
  local seen_as keyboard
  "$bin/examples/bare" "$run/bare" > "$out/bare.log" 2>&1 &
  others+=("$!")
  sleep 0.5
  before
  start bare env WAYLAND_DISPLAY="$run/bare" "$bin/nark-linux" "$page" 2 --out "$out/bare.out.png"
  seen_as=$(window_of '^nark$')
  photo 1-open
  keys -k Escape
  ends_with 1
  [[ $seen_as = *'mode 1' ]] || wrong "without layers there is no window by itself: $seen_as"
  note "without layers: $seen_as"
  # A keyboard for the moment in which wl-copy asks for it.
  wtype -s 300 -M shift -m shift -s 5000 2>> "$out/wtype.log" &
  keyboard=$!
  sleep 0.6
  WAYLAND_DISPLAY=$run/bare timeout 6 wl-copy --type image/png < "$page" > /dev/null 2>&1 ||
    wrong "wl-copy cannot copy where that needs the keyboard"
  cmp -s "$page" <(wl-paste --type image/png 2> /dev/null) || wrong "that way it does not get onto the clipboard"
  wait "$keyboard"
}

# The real portals, the one for all desks, with that of wlroots for the picture and that of GTK for
# the question. Nobody answers it.
real_portal() {
  local asks='' code
  mkdir -p "$XDG_CONFIG_HOME/xdg-desktop-portal"
  printf '%s\n' '[preferred]' default=gtk org.freedesktop.impl.portal.Screenshot=wlr \
    > "$XDG_CONFIG_HOME/xdg-desktop-portal/portals.conf"
  pipewire > "$out/pipewire.log" 2>&1 &
  others+=("$!")
  sleep 1
  bus_up "$PORTALS"
  before
  result=$out/real
  "$bin/nark-linux" > "$result.log" 2>&1 &
  app=$!
  for _ in $(seq 60); do
    asks=$(window_of portal)
    [ -z "$asks" ] && kill -0 "$app" 2> /dev/null || break
    sleep 0.5
  done
  photo asks
  if [ -n "$asks" ]; then
    real="the real portal comes up and asks, and beyond that it is NOT TRIED, it needs a person"
    note "real portal: $asks"
    ended "$app"
  else
    code=waits
    kill -0 "$app" 2> /dev/null && ended "$app" || { wait "$app"; code=$?; }
    real="the real portal does NOT ask"
    wrong "the real portal does not ask; code $code: $(cat "$result.log")"
    tail -15 "$out/bus.log"
  fi
  app=''
  still_before
  nothing_left
  bus_down
}

desk_up 2x 3200x2000 2 "$page fill"
mouse_up 1600 1000
touch "$run/mark"
sleep 0.1
cp "$page" "$run/control.png"
[ "$(left_behind)" = "$run/control.png" ] || red "it would not notice a picture that is left behind"
rm -f "$run/control.png"

way=refused
refuses "no bus" "$bin/nark-linux"
bus_up /nowhere
refuses "no portal" "$bin/nark-linux"
played_up no
refuses "a no" "$bin/nark-linux"
ended "$played"
slow
played_up
# With a list there is no picture where the desk does not say what can be seen.
mkdir -p "$XDG_CONFIG_HOME/nark" && echo KeePassXC > "$XDG_CONFIG_HOME/nark/never-with.txt"
refuses "a list" "$bin/nark-linux"
rm "$XDG_CONFIG_HOME/nark/never-with.txt"
! grep -q '^asked$' "$out/portal.log" || wrong "the desk was asked for a picture in spite of the list"
"$bin/examples/mute" > "$out/mute.log" 2>&1 &
mute=$!
others+=("$mute")
for _ in $(seq 50); do
  grep -q ready "$out/mute.log" && break
  sleep 0.1
done
[ -s "$out/mute.log" ] && kill -0 "$mute" || wrong "there is no keyboard without letters: $(cat "$out/mute.log")"
refuses "a keyboard without letters" "$bin/nark-linux"
# After the first key they are known as long as that keyboard is there, and then not one is said to be there.
wtype -k Shift_L
refuses "a keyboard that has gone" "$bin/nark-linux"
ended "$mute"
refuses "no folder" "$bin/nark-linux" --keep "$run/nowhere"
refuses "no wl-copy" env PATH=/nowhere "$bin/nark-linux"
way=two seen= how=()
two_screens
note "on the second of two screens: each time seen after$seen ms"

for way in layer window; do
  seen=
  how=()
  [ "$way" = layer ] || how=(--window)
  # The button of the page.
  story 2 915 552
  cmp -s <(part "$page" 300x80+1680+1064) <(part "$out/$way-0-page.png" 300x80+1680+1064) ||
    wrong "the desk does not show the page"
  x=915 y=552
  at_once
  goes
  keeps
  escape
  again
  note "$way: each time seen after$seen ms"
done
way=layer how=()
broken
way=scripts
scripts
way=tell
telling
way=bare
bare
mouse_down
bus_down
way=real real='nobody has asked the real portal'
real_portal
desk_down

# One and a quarter pixels to a point. The same place on the page.
way=quarter
desk_up quarter 3200x2000 1.25 "$page fill"
mouse_up 2560 1600
bus_up /nowhere
played_up
story 1.25 1464 883
note "at 1.25 the picture of the screen is $(magick identify -format '%w by %h' "$out/quarter-0-page.png")"
mouse_down
bus_down
desk_down

verdict
echo "whole: ok, with a played portal the screen goes with a click and its word onto the clipboard, and what is pasted afterwards is pixel for pixel the picture made of the same page from a file, as a layer, as a window, on the second of two screens, and at 1.25; after Esc the clipboard is as before, and so it is when the key comes once more; no picture is left on the disk; without an agent the notice says copied; an agent gets the letter, the notices say told and read, Tab chooses, and a refusal is said; $real; $(date +%T)"
