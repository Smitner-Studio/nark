# Nark on Linux

The beginning of it, for a Wayland desktop: press a key, the screen holds still, click or drag over what you mean.
When you let go of the mouse, that piece is on your clipboard, and Esc takes Nark away; with Shift held as you let go,
it goes by itself. Or write, Enter, and Enter again: then one picture with your comments beside it is there instead, or
your agent has it.

**Tried on one PC only:** NixOS with Hyprland. The tests run on Sway, without a monitor. On GNOME and KDE nobody has
tried it, nor worked with it on a distribution without Nix. [Tell us](https://github.com/Smitner-Studio/nark/issues) how it
goes on yours, and what `nark-linux --version` says.

## What it cannot do yet, and the Mac can

- **Esc twice, or the key twice, and your words are gone.** The first one only asks. There is no "Open the Last One".
- **Not every desktop lets a program copy while you still work in it;** GNOME, as far as we know, does not. There nothing
  is copied when you let go of the mouse, and after Esc there is nothing: end with Shift held, or with Enter.
- **What you had copied before the key is gone** once you have marked something, for the picture takes its place. So you
  cannot paste it into the comment; Control+V in an empty comment closes Nark, and the next one pastes the picture.
- **Nobody has tried it with an input method,** as for Chinese. It is made for one.
- There is no hat in the bar, only notices of your desktop. The name of the program in front does
  not stand under the picture.

**Until the last Enter your words are only in Nark's memory.** They are gone if Nark or the desktop crashes, if you log
out, if the screen it is on is unplugged or switched off, and, where Nark is a window, if you close it: it does not ask
first then. After that Enter they are in the picture on your clipboard, until you copy something else.

## Install it

On [NixOS](https://nixos.org), flakes switched on, this starts it once, and brings all it needs. With Nix on another
Linux nobody has tried it, and it will most likely not find the driver of your graphics card: build it there as below.

```sh
nix run "github:Smitner-Studio/nark?dir=crates/wayland"
```

And this keeps it, as `nark-linux`:

```sh
nix profile install "github:Smitner-Studio/nark?dir=crates/wayland"
```

On any other Linux, get what it is built with. On Ubuntu:

```sh
sudo apt install git curl build-essential pkg-config libfontconfig-dev libfreetype-dev libxkbcommon-dev libwayland-dev wl-clipboard mesa-vulkan-drivers
```

On Fedora:

```sh
sudo dnf install git curl gcc pkgconf-pkg-config fontconfig-devel freetype-devel libxkbcommon-devel wayland-devel wl-clipboard mesa-vulkan-drivers
```

Then [Rust](https://rustup.rs), 1.100 or newer: that of Ubuntu 26.04 is too old, so take the one from there, and open a
new terminal afterwards. Now build it, and put it where it stays:

```sh
git clone https://github.com/Smitner-Studio/nark && cd nark/crates/wayland
cargo build --release --locked
install -D target/release/nark-linux ~/.local/bin/nark-linux
```

This was built on a bare Ubuntu 26.04 and a bare Fedora 44, in some three minutes. Nobody has pressed the key on
either of them yet.

**Give it a key.** Nark hears none by itself: bind one to `nark-linux` in the settings of your desktop, and if you built it
without Nix, to its whole path, as `/home/you/.local/bin/nark-linux`. The same key once more, and it goes; if you have written words, it asks
first.

The picture of the screen comes from your desktop, through its portal, `xdg-desktop-portal` with the part for your
desktop. The first time it may ask you whether that is allowed; without it there is none. If nothing comes at all, press the
key again: Nark then says that your desktop has not answered. Where a desktop lets no program lie over everything else, Nark is a window that fills the screen.

**A file of each picture** is made only for whoever asks: bind the key to `nark-linux --keep FOLDER`.

## Tell your agent

As [on the Mac](tell-an-agent.md), but the file is `~/.config/nark/agents.json`, and homes begin with `/home`. It is
read at each press, so there is nothing to quit. Control+C, while no comment is open, copies and tells nobody. The one
line for Claude Code on the front page is for the Mac only.

## Programs that must never be in a picture

A password manager, for example. Write it into `~/.config/nark/never-with.txt`, one program in each line. Then there is
no picture while a window of it can be seen on any screen, even behind another window, and a notice says why.

```sh
nark-linux --programs
```

names the programs that have a window now, as you would write them, and says "never in a picture" behind each one that
is on your list. Look once after you have written it: a name with a slip in it protects nothing, and nobody tells you.
One word is enough: `bitwarden` also means `com.bitwarden.desktop`. The list of a Mac has another form, and is refused.

The list is empty until you fill it, and it looks at windows: not at a web page inside a browser, nor at a notification,
nor at a menu that a launcher draws over the screen, as some password pickers do. Nor does it look at the small live
pictures of windows that a bar or an overview of all workspaces may show. When you leave the workspace of such a
program, Nark waits until it has slid out. But a window that you have just closed may still fade away in front of you,
and a swipe on the touchpad that you hold half way shows two workspaces, and of neither can Nark know: wait until the
window is gone from the screen, or a picture has it.

**Only Hyprland says which windows can be seen.** On any other desktop a list means no picture at all: Nark cannot know,
so it takes none.

## What it sees, and what stays

It runs from the key until the picture is made, and after telling an agent for up to five minutes more, to hear
whether it was read. Between two presses there is no Nark. It has no network code.

Your desktop hands the picture of the screen over as a file. Nark deletes that file before it reads it. A picture you
only copied it does not write to your disk, unless you have asked for that with `--keep`, **but if your desktop keeps a history of the clipboard, that has it, and
may keep it on the disk,** also what you marked and then left with Esc. If the clipboard does not take a picture, it lies in `$XDG_RUNTIME_DIR` until you log out, and Nark says
where. What you told an agent lies in `~/.local/state/nark` for seven days, for your account only; it is cleared at
the first press after that. Beside it stand who was told last, and how many pictures you have finished, up to three: until then the layer
names its keys.

## Remove it

`nix profile remove crates/wayland`, or delete the folder you cloned and `~/.local/bin/nark-linux`. Then:

```sh
rm -rf ~/.config/nark ~/.local/state/nark
```
