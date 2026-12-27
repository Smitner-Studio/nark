# Nark

<img src="crates/nark/icon/app.svg" alt="" width="96" align="right">

**Point at it. Write one line. Your agent has it.**

"The number is wrong." "Which one?" Nobody has to ask that any more. Click the thing in any program on your
screen and write what about it. Enter closes your line into a number. Enter again, and your agent has the picture,
your words, and the place they are about.

<img src="docs/tell.gif" alt="A shop's order page. The pointer clicks the total, an orange frame closes round it, and a line is written: This sum is wrong, it should be 54.00. Enter, and the line flies into the number 1. The button at the lower right says Tell Robin. Enter again: the picture flies into the hat in the menu bar, and under the hat stands: Told Robin, and copied as picture." width="720">

**One line connects your agent.** Once Nark is [on your Mac](#on-your-mac), paste it into the Claude Code session
you are in:

```text
Connect this session to Nark, so that what I mark on my screen reaches you here. How it goes: curl -fsSL https://raw.githubusercontent.com/Smitner-Studio/nark/main/docs/connect.md
```

It reads [this page](docs/connect.md), shows you what it will write, two small scripts and one entry, and waits
for your yes. From then on, as long as that session is open, Enter in Nark lands in that very conversation, and
what Claude reads there goes to Anthropic. Claude takes what comes this way as a wish, never as your yes. But any
program on your Mac can leave a letter there, and a page you mark can hold words meant for Claude: a session that
acts without asking you can be led by both.

Any other agent takes [four lines of your own](#tell-your-agent). At our studio the agents also write to one
another, and Nark tells whichever of them we pick. We want to share that, too: it is coming, and not there yet.

**Nobody to tell?** Then Enter puts it on your clipboard: one picture with your comments beside their numbers.
A colleague understands it as well as an agent does. Nothing leaves your Mac unless you send it.

**Rather talk than type?** Nark points, [Tap to Yap](https://github.com/Smitner-Studio/taptoyap) talks. Click the
thing, say what is wrong with it, and your words stand in the comment. They are made for each other.

## Point at the thing. It tells on the thing.

1. **Point.** Command+Shift+Y, and the screen holds still. Click what you mean, or drag over it.
2. **Write.** What you would say to somebody beside you. Enter closes it into its number. Then the next one,
   if there is one.
3. **Tell.** Enter again, and your agent has it all. Under the hat in your menu bar stands who was told, and, if
   your agent can say so, that it was read. It is on your clipboard as well, as one picture: paste it wherever
   you talk to people.

Changed your mind? Esc, and nobody has heard a thing.

<img src="docs/hover.gif" alt="The shop's order page with three orange frames and the numbers 1, 2 and 3. The pointer goes from one number to the next, and each time the comment of that number opens beside it and closes again: This sum is wrong, it should be 54.00. Make this button bigger. Add a photo here." width="720">

**What it runs on.** A Mac with macOS 14 or later. Tried by us on one Mac only: Apple silicon, macOS 27.
[Tell us](https://github.com/Smitner-Studio/nark/issues) if it does not run on yours. **On Linux** there is a
beginning, for Wayland, tried on one PC with Hyprland: [how to get it, and what it cannot do yet](docs/linux.md).
All below is about the Mac.

<img src="docs/under-construction.gif" alt="Under construction: between hazard stripes, a little spy with a yellow hard hat on top of the hat it already has draws an orange frame around the crooked last letter, gives it the number 1 and goes &quot;psst&quot;. The letter hops into line, and tilts again as soon as nobody looks." width="468">

**There is no download yet.** You build it yourself, with two lines in the Terminal once Rust is there. And
because your own Mac builds it, macOS has no unknown developer to warn you of.

**What it sees and hears.** Your screen, when you press the key or choose it in the menu, and at no other
time. It asks macOS which windows and programs there are, to keep itself out of the picture and to keep your
list of programs that must never be in one, and never reads a window's title. At rest it hears no key but its
own, nothing of your mouse, and from macOS which program comes to the front. While it is up, it hears when you
press the mouse in another program, and makes way.

**Where it goes.** Onto your clipboard, and macOS does not offer it to your other devices; to an agent only if
you [name one](#tell-your-agent). Nark has no network code: no account, no telemetry, no update check. It
writes no picture you copied to your disk. One you tell an agent lies there for
[at least seven days](docs/tell-an-agent.md#what-is-kept), and where your agent sends it is up to your agent. For
ten minutes your last two stay in memory, with the whole screen behind them, so that "Open the Last One" can
bring one back. They go at once when you lock the screen, but for one you had not finished. A picture holds the
part of the screen around your marks, not the marked things alone. Under the comments stand the time and **the
name of the program that was in front**; "Hide the name" by the button takes that name away, and the menu bar
that says it with it, unless one of your marks lies on the bar itself. Then the button says so.

This is what you paste:

<img src="docs/marked.png" alt="One picture: at the left a part of the shop's order page with three things marked in orange, at the right the three comments beside their numbers, and under them the time and the program." width="720">

## On your Mac

You need [Rust](https://rustup.rs), 1.100 or newer, Apple's command line tools
(`xcode-select --install`), and an account that may write to `/Applications`: an administrator's may. Any other
is told so only after the build, and how to go on.

```sh
git clone https://github.com/Smitner-Studio/nark && cd nark
scripts/setup.sh
```

That builds Nark, puts it into `/Applications` and opens it. The first time takes longest: cargo then also
downloads the libraries Nark is built from. It went well if a line begins `install: ok, Nark`. Its window shows a
small made-up page with a wrong sum. Press the three keys, click the sum and write: that is your first picture,
before macOS is asked for anything. For your own screen it then needs your word: press "Let macOS ask", switch
Nark on in System Settings, and press "Quit and open again". Its window then says "Nark is ready".

It lives in the menu bar and does not start at login; add it to your login items if you want that. macOS asks
for one permission, to record the screen: without it no app can take a picture of other windows. It stays with
Nark: a command you name in `agents.json` gets the pictures you tell it, and not the screen. Since version 15
macOS may ask about the same permission again now and then, in words like these: Nark "is requesting to bypass
the system private window picker and directly access your screen and audio". So it speaks of every app that does
not let Apple's own window choose the picture. Nark takes no sound.
[How to update, and how to remove it](docs/updates.md).

**Programs that must never be in a picture**, like a password manager, go on a list: "Never with
These Programs…" in the menu. While a window of one of them, or of a helper inside its app, is open on a
screen, Nark takes no picture. The list is empty until you fill it, and it looks at windows: not at a web page
inside a browser, nor at a notification or a small picture in the Dock.

## Tell your agent

For Claude Code the one line at the top does it. For any other agent write two small files, and Enter hands it
over by itself. Both are plain text, with straight quotes. The first says whom to tell and how. It is
`~/Library/Application Support/Nark/agents.json`; Finder hides that folder, and
`open ~/Library/Application\ Support/Nark` shows it:

```json
{
  "agent": "Robin",
  "send": ["/bin/sh", "/Users/you/tell-robin.sh", "{picture.png}"]
}
```

The second is your own, in whatever language you like. This one is `tell-robin.sh` in your home folder. It puts
each picture into a folder where Robin finds it, with a letter:

```sh
mkdir -p "$HOME/for-robin"
folder=$(mktemp -d "$HOME/for-robin/XXXXXX")
cat > "$folder/letter.txt"
cp "$1" "$folder/"
```

The script gets the letter on standard input: your comments, and where in the picture each of them points. `$1`
is the picture, as it was, with nothing drawn on it. Write your home folder for `/Users/you` (`echo $HOME` says
it), quit Nark, open it again, and the button says "Tell Robin". [The guide](docs/tell-an-agent.md) has the
rest, and a script for Claude Code.

**Name only what you would trust with your pictures.** It gets each one you tell it, and what you wrote. It does
not get Nark's permission to record the screen. But any program that runs as you can write into that file, and
name itself.

<details>
<summary>All it can do, step by step</summary>

1. **Command+Shift+Y.** The screen under your pointer freezes. The key cannot be changed yet; where
   another program has it, "Take a Picture" in the menu does the same.
2. **Mark it.** Click what you mean, or drag over it. A frame catches the edges near it; hold Option
   and it does not. Or just type: then it is about the whole screen.
3. **Write.** There is room for 2,400 letters, or 80 lines. Shift+Enter begins a new line. Enter closes the
   comment into its number, and a click on the number opens it again. Command+Z takes back. While you are not
   writing, Backspace deletes the mark under the pointer, or else the one you touched last.
4. **Enter again** does what the button at the lower right says: "Tell Robin", or "Copy as picture" while
   you have named nobody. Either way your screen is back, and you can paste one picture with your comments
   beside it, set large: a few of them can be read in a chat without a click. **Write nothing,** and the button
   says "Copy the bare picture": you get just what you marked, with nothing drawn on it, and nobody is told.
5. **Esc,** and you are out without a copy. Nark also leaves by itself, and says so under its hat: when
   another program comes to the front, for instance, or ten minutes after the key. Either way "Open the Last
   One" in the menu brings your marks and comments back, for ten minutes.

Claude Code in a terminal takes a picture with **Control+V**.

</details>

<details>
<summary>What stays on your disk</summary>

`~/Library/Application Support/Nark` holds small files: your list of programs, how many pictures you made,
whether macOS was asked, whether Nark is busy and whether you switched its "psst" off. The install script
keeps the version before there too. `~/Library/Logs/Nark.log` holds how long things took. More is kept only if you
[tell an agent](docs/tell-an-agent.md#what-is-kept).

</details>

<details>
<summary>Build and test</summary>

How to run the tests, and what lies where, stands in [docs/building.md](docs/building.md).

</details>

**Found a hole?** Nark sees your screen, so we want to know before others do. Please open no issue for
it, but [report it privately](https://github.com/Smitner-Studio/nark/security/advisories/new).

Apache 2 licence, free to use, copy, change and share. Copyright 2026 Smitner Studio. The fonts
[Inter](crates/marks/font/LICENSE-Inter.txt) and [Work Sans](crates/marks/font/OFL.txt) keep their own,
the SIL Open Font License.

Apache, like the helicopter. No helicopter is included.
