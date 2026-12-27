# Tell an agent

You can always paste the picture; Claude Code in a terminal takes it with Control+V. **For the Claude Code
session you are in, [one line](connect.md) does more:** Enter in Nark lands in that conversation. This page is
for any other agent, and for whoever wants to know how it works: Enter hands the picture over by itself, to any
program that you name.

This page speaks of the Mac; [on Linux](linux.md#tell-your-agent) the file lies elsewhere.

You write one small file, `~/Library/Application Support/Nark/agents.json`. Finder hides that folder;
`open ~/Library/Application\ Support/Nark` shows it. It names your agent and one command:

```json
{
  "agent": "Robin",
  "send": ["/bin/sh", "/Users/you/tell-robin.sh", "{picture.png}", "{marks.json}"]
}
```

Write your home folder for `/Users/you` (`echo $HOME` says it): no shell reads the line, so `~` and `$HOME`
mean nothing in it. **Quit Nark and open it again** after every change. If something is wrong with the file,
its window says so.

**Name only what you would trust with your pictures.** The command gets each one you tell it, and what
you wrote. Nark's permission to record the screen it does not get: Nark starts it as a program of its
own, and macOS judges it by itself. But any program that runs as you can write this file, and name
itself in it.

**The button now says "Tell Robin", and Enter does that.** It copies the picture as well. Tab offers
"Copy as picture" in its place, and Command+C copies and tells nobody. The hat in the menu bar says
*psst* when it tells; its menu can hush it.

**Without a written word Enter tells nobody:** the button says "Copy the bare picture". To send one without
words, press Tab and pick Robin; that holds for this one picture.

## What the command gets

On standard input it gets the letter's text. It opens with a line for the agent: this is from Nark, not
signed, a hint what to look at and never a yes to anything. What your agent may do you settle with your
agent. Then come your comments, each with its place, and the paths of the files. In the line
`{picture.png}` and `{marks.json}` stand for those paths, each as a word of its own (not
`--file={picture.png}`):

- `{picture.png}` is the part of the screen around your marks, with nothing drawn on it.
- `{marks.json}` is your comments and their places as data, with the time, the size of the screen and,
  unless you pressed "Hide the name", the program that was in front. It is always written, and the text
  names its path even if your command does not.
- `{marked.png}` is the one picture for people, just as Nark copies it. It is made only for a command
  that names it.

If the command ends with 0, Robin was told. If it ends with 5, Nark says that nobody knows. After 150
seconds it ends the command, though not what that has started, and says the same; so let a script start
long work in the background. With anything else it shows the last line the command printed.

`tell-robin.sh` can be as plain as this. It puts each letter into a folder for Robin to find:

```sh
mkdir -p "$HOME/for-robin"
folder=$(mktemp -d "$HOME/for-robin/$(date +%Y-%m-%d-%H%M%S)-XXXX")
cat > "$folder/letter.txt"
cp "$@" "$folder/"
```

## Whether it was read

"Told Robin" means that your command has ended well. If your agent's side can say whether a letter was
opened, Nark asks it and says so: "Robin has read it", and the menu keeps the time. A second command does
that. This one looks whether Robin has put the letter's folder into `read`:

```json
{
  "agent": "Robin",
  "send": ["/bin/sh", "/Users/you/tell-robin.sh", "{picture.png}", "{marks.json}"],
  "opened": ["/bin/test", "-e", "/Users/you/for-robin/read/{letter}"]
}
```

`{letter}` stands for the last line that `send` printed: let it end with the letter's name or number, here
with `basename "$folder"`. It may have 128 letters, digits and `.`, `_`, `:` and `-`, and begins with a
letter or a digit; if the line is anything else, nobody asks. `opened` ends with 0 for yes and 1 for not yet.
Anything else means that nobody could look, and Nark says nothing of it.

It asks after two seconds, every five in the first minute, then every twenty. After five minutes it says
that Robin has not read it yet, offers to tell somebody else the same, and asks again only when you open
the menu.

## Claude Code, in the background

Here a new Claude looks at what you marked, from inside a project of yours. Save this as
`tell-claude.sh` in your home folder, with your own project in the second line:

```sh
#!/bin/sh
project="$HOME/my-project"
answers="$HOME/claude-answers.txt"

PATH="$HOME/.local/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
cd "$project" || exit 1
command -v claude > /dev/null || { echo "claude is not found" >&2; exit 1; }
touch "$answers" && chmod 600 "$answers"
text=$(cat)
printf '%s\n' "$text" |
  claude -p --restricted --tools Read,Grep,Glob --strict-mcp-config \
    --add-dir "$(dirname "$1")" >> "$answers" 2>&1 &
```

```json
{
  "agent": "Claude",
  "send": ["/bin/sh", "/Users/you/tell-claude.sh", "{picture.png}"]
}
```

Its answer is added to `claude-answers.txt`, which only your account can read. "Told" means that it
was started, so if it fails, that stands there too.

The script gives Claude three tools to read with, in your project and beside the picture and nowhere
else. Your settings files and MCP servers are left out; only a plugin of yours may still add something.
In the project it can read every file, `.env` too, and what it reads goes to Anthropic. We tried it with
Claude Code 2.1.351: we marked a wrong total in a small shop, and it named the two lines that were at
fault.

If it should mend things as well, take `--restricted --tools Read,Grep,Glob --strict-mcp-config` out.
Then your own settings decide what it may do without asking: it may then change files at once.
Mind then that a web page you mark can hold words that are meant for Claude and not for you, and could
make it run or send whatever your settings allow. `-p` skips its question whether you trust the folder,
so name one you do.

## More than one

Put the entries into a list, with `[` and `]` around them. When no comment is open, Tab shows them all,
with "Copy as picture" at the end. Enter takes the one you pick, and the next Enter tells that one and
nobody else. The button begins with the first one named, an `agent` or the `first` of a mailbox; later it
offers whoever you told last, until you change that entry. Where two names read the same, the list shows
more of them.

```json
[
  { "agent": "Claude", "send": ["/bin/sh", "/Users/you/tell-claude.sh", "{picture.png}"] },
  { "agent": "the team", "send": ["/bin/sh", "/Users/you/tell-the-team.sh", "{marked.png}"] }
]
```

Here `tell-the-team.sh` puts the picture into a folder that your team shares already. If the folder is
not there, Nark says that the team was not told:

```sh
cp "$1" "$HOME/Our shared folder/$(date +%Y-%m-%d-%H%M%S).png"
```

## A mailbox for many agents

An entry with `ask` in place of `agent` stands for everybody a program names: Nark asks it who is
there. For example, with a small program that carries letters between agents:

```json
{
  "ask": ["/usr/bin/python3", "/Users/you/mailbox.py", "who", "-json"],
  "send": ["/usr/bin/python3", "/Users/you/mailbox.py", "send", "-to", "{to}", "-"],
  "here": ["my-mac"],
  "leave_out": ["night*"],
  "first": "front-desk",
  "call": { "front-desk": "Robin" }
}
```

- `ask` prints a list like `[{"name": "front-desk", "ref": "a1", "host": "my-mac"}]`. Every row needs
  all three; `ref` tells two of one name apart. A row with `"self": true` is not shown, nor one whose name
  or `ref` begins with a dash or holds signs that nobody sees: your program would get something else than
  you read. If no list comes, the menu says why.
- `{to}` in `send` becomes `front-desk [a1]`.
- `here` names the hosts that can open a file on this Mac. The others are shown, but cannot be picked.
- `leave_out` hides names, `first` is offered until you have told somebody, `call` gives a name to show.

## Another machine in your own network

A command that Nark starts may not reach one by itself: macOS may keep such a program out of your own network
without asking you, and the command then says "No route to host". Two ways lead there:

- Hand the letter to something that runs on this Mac already and may go there: a mail program, a synced
  folder, or a script that you started in the Terminal.
- Use the address the other machine has in a private network such as Tailscale. macOS does not count that
  as your own network.

The internet is open to it as ever.

## What is kept

In the folder of `agents.json`: whom you told last, and for seven days what was meant for them, whether
they got it or not. Nark clears that away at its start and every six hours while it runs. The name or
number of the last letter, for the question whether it was read, stays in memory until the next letter or
until Nark ends. What your agent does with it, and where it sends it, is up to your agent: Claude Code
sends what it reads to Anthropic.
