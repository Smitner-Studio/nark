# What hand.sh and whole.sh have in common: a mouse and a keyboard, and what is checked with them.
# `way` is the case they are at. For whoever has sourced desk.sh.

wrong=()
wrong() {
  wrong+=("$way: $1")
  echo "WRONG, $way: $1"
}

# What is worth knowing stands once more at the end.
note() {
  echo "$1" | tee -a "$out/notes.txt"
}

# One line for each thing the mouse does, as examples/pointer.rs reads them.
mouse() {
  local line
  for line in "$@"; do
    echo "$line" >&3
    sleep 0.1
  done
  sleep 0.2
}

click() { # X Y
  mouse "to $1 $2" down up
}

# As wtype takes them. It brings a keyboard of its own, which the program has to notice first.
keys() {
  LC_ALL=C.UTF-8 wtype -s 500 "$@" -s 200 2>> "$out/wtype.log" || wrong "wtype cannot type: $*"
}

photo() { # STEP
  sleep 0.5
  grim "$out/$way-$1.png" || wrong "$1 cannot be photographed"
}

# A part of a picture as bare pixels: PICTURE GEOMETRY.
part() {
  magick "$1" -alpha off -crop "$2" +repage -depth 8 ppm:-
}

# Starts a program and waits until it is seen: CASE COMMAND...
start() {
  local from
  result=$out/$way-$1
  shift
  ground=$(colour)
  from=$(date +%s%N)
  "$@" > "$result.log" 2>&1 &
  app=$!
  for _ in $(seq 400); do
    [ "$(colour)" = "$ground" ] || break
    sleep 0.01
  done
  seen="$seen $((($(date +%s%N) - from) / 1000000))"
  # The edges of the page are found by then.
  sleep 1
}

# Whether the program is still there, as it should be after STEP.
stays() {
  sleep 0.3
  kill -0 "$app" 2> /dev/null && return
  wrong "the program is gone after: $1"
  return 1
}

ends_with() { # CODE
  local code=none
  for _ in $(seq 200); do
    kill -0 "$app" 2> /dev/null || { wait "$app"; code=$?; break; }
    sleep 0.05
  done
  [ "$code" != none ] || ended "$app"
  app=''
  [ "$code" = "$1" ] || { wrong "${result##*/} ends with $code and not with $1"; tail -5 "$result.log"; }
  [ "$(colour)" = "$ground" ] || { sleep 0.5; [ "$(colour)" = "$ground" ]; } || wrong "the desk is not free again"
}

# What was written: a line for each region, its place on the page in pixels and its words as JSON.
wrote() { # LINE...
  local all wide high picture
  printf '%s\n' "$@" > "$result.expected"
  jq -r '.screen.scale as $s | .crop as $c | .regions[]
    | "\([.x + $c.x * $s, .y + $c.y * $s, .width, .height] | map(round) | join(" ")) \(.text | @json)"' \
    "$result.out.json" > "$result.regions" 2>> "$result.log" || wrong "${result##*/}: no JSON"
  diff "$result.expected" "$result.regions" || wrong "${result##*/}: other regions than expected (<)"
  all=$(magick identify -format '%m %w %h' "$result.out.png" 2>> "$result.log")
  read -r picture wide high <<< "$all"
  [ "$picture" = PNG ] && [ "$wide" -gt "$(jq .picture.width "$result.out.json")" ] &&
    [ "$high" -ge "$(jq .picture.height "$result.out.json")" ] || wrong "${result##*/}: the picture is $all"
  note "$way: ${result##*/} is $all"
}

# What cannot be done is one sentence, and code 2.
refuses() { # WHAT COMMAND...
  local what=$1 said code
  shift
  said=$(timeout 20 "$@" 2>&1)
  code=$?
  [ "$code" = 2 ] && [ "$(wc -l <<< "$said")" = 1 ] || wrong "$what: code $code, and it says: $said"
  note "$what: $said"
}

mouse_up() { # WIDE HIGH
  # If the mouse dies, that is one thing that is wrong, and not the end of this script.
  trap '' PIPE
  mkfifo "$run/mouse"
  "$bin/examples/pointer" "$1" "$2" < "$run/mouse" > "$out/pointer.log" 2>&1 &
  mouse=$!
  exec 3> "$run/mouse"
  sleep 0.5
}

mouse_down() {
  kill -0 "$mouse" 2> /dev/null || wrong "the mouse is dead: $(cat "$out/pointer.log")"
  exec 3>&-
  ended "$mouse"
  mouse=''
  rm -f "$run/mouse"
}

# The code itself, and then all that is wrong.
verdict() {
  way=code
  check_code
  [ "$clippy" = yes ] || { wrong "clippy"; grep -A 12 -E '^(error|warning)' "$out/clippy.log" | head -80; }
  [ "$format" = yes ] || { wrong "the format"; head -60 "$out/fmt.diff"; }
  echo "$name: what it saw"
  cat "$out/notes.txt"
  if [ ${#wrong[@]} -gt 0 ]; then
    printf 'wrong: %s\n' "${wrong[@]}"
    red "${#wrong[@]} things are wrong, see above; $(date +%T)"
  fi
}

# A bus of its own, with the services in these folders: DATA_DIRS
bus_up() {
  XDG_DATA_DIRS=$1 XDG_CURRENT_DESKTOP=sway dbus-daemon --config-file="$SESSION_BUS" --nofork \
    --print-address=1 > "$run/bus" 2>> "$out/bus.log" &
  bus=$!
  others+=("$bus")
  for _ in $(seq 50); do
    [ -s "$run/bus" ] && break
    sleep 0.1
  done
  # A desk may add an address of its own in /etc/dbus-1, and zbus takes two for one bus with a wrong name.
  DBUS_SESSION_BUS_ADDRESS=$(head -1 "$run/bus" | cut -d ";" -f 1)
  export DBUS_SESSION_BUS_ADDRESS
}

bus_down() {
  ended "$bus"
  unset DBUS_SESSION_BUS_ADDRESS
}

played_up() { # [no | less]
  "$bin/examples/portal" "$run/the screen.png" "$@" > "$out/portal.log" 2>&1 &
  played=$!
  others+=("$played")
  for _ in $(seq 50); do
    grep -q ready "$out/portal.log" && return
    sleep 0.1
  done
  red "nobody plays the portal, see out/$name/portal.log"
}
