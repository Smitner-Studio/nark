# Nark

<img src="crates/nark/icon/app.svg" alt="" width="96" align="right">

**Point at it. Write one line. Your agent has it.**

"The number is wrong." "Which one?" Nobody has to ask that any more. Click the thing in any program on your
Mac and write what about it. Enter closes your line into a number. Enter again, and your agent has the picture,
your words, and the place they are about.

<img src="docs/tell.gif" alt="A shop's order page. The pointer clicks the total, an orange frame closes round it, and a line is written: This sum is wrong, it should be 54.00. Enter, and the line flies into the number 1. The button at the lower right says Tell Robin. Enter again: the picture flies into the hat in the menu bar, and under the hat stands: Told Robin, and copied as picture." width="720">

**One line connects your agent.** Paste it into the Claude Code session you are in:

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
3. **Tell.** Enter again, and your agent has it all. It is on your clipboard as well, as one picture: paste it
   wherever you talk to people.

Changed your mind? Esc, and nobody has heard a thing.

<img src="docs/marked.png" alt="A shop's order page with three things marked in orange, and the three comments beside it." width="720">

**What it runs on.** A Mac with macOS 14 or later. Tried by us on one Mac only: Apple silicon, macOS 27.
[Tell us](https://github.com/Smitner-Studio/nark/issues) if it does not run on yours. Linux comes later.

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
[at least seven days](docs/tell-an-agent.md#what-is-kept), and where your agent sends it is up to your agent. But
your last pictures stay in its memory until you quit it, with the whole screen behind them, also if you left
with Esc. "Open the Last One" takes it from there. A picture holds the part of the screen around your marks, not
the marked things alone. Under the comments stand the time and **the name of the program that was in front**;
"Hide the name" by the button takes that name away, but not where macOS itself shows it: in the menu bar, if your
marks reach up there.

## On your Mac

You need [Rust](https://rustup.rs), 1.100 or newer, Apple's command line tools
(`xcode-select --install`), and an account that may write to `/Applications`.

```sh
git clone https://github.com/Smitner-Studio/nark && cd nark
scripts/setup.sh
```

That builds Nark, puts it into `/Applications` and opens it. It went well if a line begins
`install: ok, Nark`. Then it needs your word: press "Let macOS ask", switch Nark on in System
Settings, and press "Quit and open again". Its window then says "Nark is ready".

It lives in the menu bar and does not start at login; add it to your login items if you want that. macOS asks
for one permission, to record the screen: without it no app can take a picture of other windows. Nark lends it
to every command you name in `agents.json`, and to whatever that starts; and any program that runs as you can
write into that file, and so see your screen as well.
[How to update, and how to remove it](docs/updates.md).

**Programs that must never be in a picture**, like a password manager, go on a list: "Never with
These Programs…" in the menu. While a window of one of them is open on a screen, Nark takes no
picture. The list is empty until you fill it, and it looks at windows: not at a web page inside a browser,
nor at a notification or a small picture in the Dock.

## Tell your agent

For Claude Code the one line at the top does it. For any other agent write two small files, and Enter hands it
over by itself. The first says whom to tell and how. It is `~/Library/Application Support/Nark/agents.json`:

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
is the picture, as it was, with nothing drawn on it. Write your own name for `you`, quit Nark, open it again,
and the button says "Tell Robin". [The guide](docs/tell-an-agent.md) has the rest, and a script for Claude Code.

**Name only what you would trust with your screen.** To macOS that program is a part of Nark, and can record
the screen without being asked.

<details>
<summary>All it can do, step by step</summary>

1. **Command+Shift+Y.** The screen under your pointer freezes. The key cannot be changed yet; where
   another program has it, "Take a Picture" in the menu does the same.
2. **Mark it.** Click what you mean, or drag over it. A frame catches the edges near it; hold Option
   and it does not. Or just type: then it is about the whole screen.
3. **Write.** There is room for 2,400 letters, or 80 lines. Enter closes the comment into its number, and
   a click on the number opens it again. Command+Z takes back. While you are not writing, Backspace deletes
   the mark under the pointer, or else the one you touched last.
4. **Enter again** does what the button at the lower right says: "Tell Robin", or "Copy as picture" while
   you have named nobody. Either way your screen is back, and you can paste one picture with your comments
   beside it, set large: a few of them can be read in a chat without a click.
5. **Esc,** and you are out without a copy. "Open the Last One" in the menu brings the marks back,
   until you quit Nark.

Claude Code in a terminal takes a picture with **Control+V**.

</details>

<details>
<summary>What stays on your disk</summary>

`~/Library/Application Support/Nark` holds small files: your list of programs, how many pictures you made,
whether macOS was asked, whether Nark is busy and whether it is hushed. The install script keeps the
version before there too. `~/Library/Logs/Nark.log` holds how long things took. More is kept only if you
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
