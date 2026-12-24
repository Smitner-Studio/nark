<img src="docs/under-construction.gif" alt="Under construction: between hazard stripes, a little spy with a yellow hard hat on top of the hat it already has draws an orange frame around the crooked last letter, gives it the number 1 and goes &quot;psst&quot;. The letter hops into line, and tilts again as soon as nobody looks." width="468">

# Nark

<img src="crates/nark/icon/app.svg" alt="" width="96" align="right">

**Do you have complaints? Good. Point at one.**

Click a thing in any program and write what is wrong with it. Out comes one picture with your comments beside
their numbers. A colleague understands it as well as an AI agent does, and nothing leaves your Mac unless you
send it.

## Point at the thing. It tells on the thing.

1. **Point.** Command+Shift+Y, and the screen holds still. Click what you mean, or drag over it.
2. **Write.** What you would say to somebody beside you. Enter closes it into its number. Then the next one.
3. **Tell.** Enter again, and it is all one picture on your clipboard. Paste it wherever you talk to them.

Changed your mind? Esc, and nobody has heard a thing.

<img src="docs/marked.png" alt="A shop's order page with three things marked in orange, and the three comments beside it." width="720">

For one remark macOS's own screenshot is enough. From two on, take this.

**What it runs on.** A Mac with macOS 14 or later. Tried by us on one Mac only: Apple silicon, macOS 27.
[Tell us](https://github.com/Smitner-Studio/nark/issues) if it does not run on yours. Linux comes later.
**There is no download yet;** you build it yourself, with two lines in the Terminal once Rust is there. And
because your own Mac builds it, macOS has no unknown developer to warn you of.

**What it sees and hears.** Your screen, when you press the key or choose it in the menu, and at no other
time. It asks macOS which windows and programs there are, to keep itself out of the picture and to keep your
list of programs that must never be in one, and never reads a window's title. At rest it hears no key but its
own, and nothing of your mouse. While it is up, it hears when you press the mouse in another program, and
makes way.

**Where it goes.** Onto your clipboard, and macOS does not offer it to your other devices; to an agent only if
you [name one](#tell-your-agent). Nark has no network code: no account, no telemetry, no update check. It
writes no picture you copied to your disk; one you tell an agent lies there for
[at least seven days](docs/tell-an-agent.md#what-is-kept). But your last pictures stay in its memory until you
quit it, with the whole screen behind them, also if you left with Esc. "Open the Last One" takes it from there.
A picture holds the part of the screen around your marks, not the marked things alone. Under the comments
stand the time and **the name of the program that was in front**; "Hide the name" by the button takes that
name away.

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

Paste the picture, as to anybody. Or write two small files, and Enter hands it over by itself. The first says
whom to tell and how. It is `~/Library/Application Support/Nark/agents.json`:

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

At our studio the agents write to one another, and Nark tells whichever of them we pick. We want to share that
as well. It is coming, and not there yet.

<details>
<summary>All it can do, step by step</summary>

1. **Command+Shift+Y.** The screen under your pointer freezes. The key cannot be changed yet; where
   another program has it, "Take a Picture" in the menu does the same.
2. **Mark it.** Click what you mean, or drag over it. A frame catches the edges near it; hold Option
   and it does not. Or just type: then it is about the whole screen.
3. **Write.** There is room for 2,400 letters, or 80 lines. Enter closes the comment into its number, and
   a click on the number opens it again. Command+Z takes back. While you are not writing, Backspace deletes
   the mark under the pointer, or else the one you touched last.
4. **Enter again** does what the button at the lower right says: Copy as picture. Your screen is back,
   and you can paste one picture with your comments beside it, set large: a few of them can be read in a
   chat without a click.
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
