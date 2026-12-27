# What still.sh, hand.sh and whole.sh have in common: the build, and a desk of its own, a Sway without a monitor
# that draws in software. Whoever sources this has set `name`, and the arguments are the tools it needs
# besides. Afterwards all is built, `bin` is the folder of the programs, and the pictures and logs go
# into `out`.

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
out=$root/out/$name

red() {
  echo "$name: RED, $1"
  exit 1
}

if [ -z "${NARK_DESK:-}" ]; then
  command -v nix > /dev/null || red "nix is missing"
  export NARK_DESK=1
  nix develop "$here" -c true || red "nix cannot make the shell of crates/wayland/flake.nix"
  exec nix develop "$here" -c "$here/$name.sh"
fi

mkdir -p "$out" && rm -f "${out:?}"/*

# What is missing is said before anything long begins.
missing=()
for tool in cargo cc grim magick pkg-config sway swaybar swaybg swaymsg wtype "$@"; do
  command -v "$tool" > /dev/null || missing+=("$tool")
done
for library in fontconfig freetype2 wayland-client xkbcommon; do
  pkg-config --exists "$library" || missing+=("$library.pc")
done
drivers=("${SOFTWARE_VULKAN:-}"/lvp_icd*.json)
[ -e "${drivers[0]}" ] || missing+=("Mesa's lavapipe")
[ ${#missing[@]} -eq 0 ] || red "the shell lacks: ${missing[*]}"
export VK_DRIVER_FILES=${drivers[0]}

cd "$here" || red "there is no $here"
# GPUI's larger crates need over 1.5 GB each while they are compiled.
export CARGO_TARGET_DIR=$root/target/wayland CARGO_BUILD_JOBS=${NARK_JOBS:-4}
echo "$name: crates, $(date +%T)"
cargo metadata --format-version 1 2> "$out/crates.log" > /dev/null ||
  { cat "$out/crates.log"; red "the crates do not resolve"; }
# Without what this crate does not need: this one belongs into the repository.
cp Cargo.lock "$out/Cargo.lock"
cargo fmt --check > "$out/fmt.diff" 2>&1 && format=yes || format=no
echo "$name: build, $(date +%T)"
cargo build --release --bins --examples > "$out/build.log" 2>&1 ||
  { grep -A 14 '^error' "$out/build.log" | head -150; red "it does not build, see out/$name/build.log"; }
bin=$CARGO_TARGET_DIR/release

page=$root/crates/nark/test/page.png

export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
unset DISPLAY WAYLAND_DISPLAY
run=$(mktemp -d)
# No program of the walk knows the home of whoever starts it, so nothing can be left behind there.
export CARGO_HOME=${CARGO_HOME:-$HOME/.cargo} HOME=$run/home
mkdir "$HOME"
export XDG_RUNTIME_DIR=$run XDG_CONFIG_HOME=$run/config XDG_CACHE_HOME=$run/cache XDG_STATE_HOME=$run/state
export SWAYSOCK=$run/sway.sock
desk='' app='' mouse='' others=()
trap 'kill $app $mouse "${others[@]}" $desk 2> /dev/null' EXIT

# One place on the screen where the work is, as its colour.
spot=400,400
colour() {
  grim -g "$spot 1x1" -t ppm - 2> /dev/null | tail -c 3 | od -An -tx1
}

ended() {
  kill "$1" 2> /dev/null
  wait "$1" 2> /dev/null
}

# A desk with a plain ground and a bar, so whatever looks like the page comes from the layer.
desk_up() { # NAME SIZE SCALE [GROUND]
  printf '%s\n' "xwayland disable" "output * mode --custom $2@60Hz scale $3" \
    "output * bg ${4:-#2e5c8a solid_color}" "bar {" "  position top" "}" > "$run/sway.conf"
  sway -c "$run/sway.conf" > "$out/$1.sway.log" 2>&1 &
  desk=$!
  for _ in $(seq 100); do
    swaymsg -t get_outputs > "$out/$1.outputs.json" 2> /dev/null && break
    sleep 0.1
  done
  for socket in "$run"/wayland-*; do
    case $socket in *.lock) ;; *) export WAYLAND_DISPLAY=${socket##*/} ;; esac
  done
  [ -S "$run/${WAYLAND_DISPLAY:-}" ] || red "sway does not start, see out/$name/$1.sway.log"
  sleep 2
  grim "$out/$1.desk.png" || red "the desk cannot be photographed"
}

desk_down() {
  ended "$desk"
  desk=''
  rm -f "$run"/wayland-* "$SWAYSOCK"
  unset WAYLAND_DISPLAY
}

check_code() {
  echo "$name: clippy, $(date +%T)"
  cargo clippy --release --all-targets --keep-going -- -D warnings > "$out/clippy.log" 2>&1 && clippy=yes || clippy=no
}
