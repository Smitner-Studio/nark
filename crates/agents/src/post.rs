//! Asking for the list and sending a letter: a program with its arguments as a list, never a
//! shell, and always with an end to the waiting.

use crate::apart;
use crate::people::parse;
use crate::settings::blank;
use crate::{Letter, Person, Target};
use seen::seen_in_a_line;
use std::io::{ErrorKind, Read, Write};
use std::process::Stdio;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

const ASK: Duration = Duration::from_secs(20);
/// Long enough for a sender that tries again by itself while its line is away.
const SEND: Duration = Duration::from_secs(150);
/// Whether a letter was opened is asked again and again, so no answer is waited for long.
const OPENED: Duration = Duration::from_secs(5);
/// A letter's number is no longer than this.
const LONGEST: usize = 128;
/// What a program said is all there once it has ended. Something it left running may hold the line
/// open for hours, and nobody waits for that.
const LAST_WORDS: Duration = Duration::from_secs(2);
/// How the sender ends when a letter may or may not have gone.
const UNSURE: i32 = 5;

/// What became of a letter.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Taken,
    /// Taken, and [`opened`] can be asked for it by this number.
    TakenAs(String),
    /// It may have gone or not.
    Unsure,
    Refused(String),
    /// Refused, and macOS may have kept the command from another machine in the person's network.
    KeptIn(String),
}

struct Ran {
    code: Option<i32>,
    out: String,
    err: String,
}

pub fn ask(target: &Target) -> Result<Vec<Person>, String> {
    if target.ask.is_empty() {
        return Ok(target.agent.iter().map(|name| Person::only(name, target.place)).collect());
    }
    let ran = run(&target.ask, "", ASK).map_err(|failed| match failed {
        Failed::Begin(why) | Failed::Late(why) => why,
    })?;
    if ran.code != Some(0) {
        return Err(reason(&ran));
    }
    parse(&ran.out, target).ok_or_else(|| "the answer is not a list".into())
}

/// Sends once. Whether to try again is for the owner to say.
pub fn send(target: &Target, to: &Person, letter: &Letter) -> Answer {
    let text = letter.as_text();
    let address = to.address();
    let path_of = |name: &str| {
        let attachment = letter.attachments.iter().find(|a| a.name == name)?;
        Some(attachment.path.display().to_string())
    };
    let fill = |word: &String| {
        let stands_for = match blank(word) {
            Some("to") => Some(address.clone()),
            Some(name) => path_of(name),
            None => None,
        };
        stands_for.unwrap_or_else(|| word.clone())
    };
    let command: Vec<_> = target.send.iter().map(fill).collect();
    match run(&command, &text, SEND) {
        Ok(ran) if ran.code == Some(0) => match number(&ran.out) {
            Some(number) if !target.opened.is_empty() => Answer::TakenAs(number),
            _ => Answer::Taken,
        },
        // Without a code it was ended from outside, in the middle of whatever it did.
        Ok(ran) if ran.code.is_none_or(|code| code == UNSURE) => Answer::Unsure,
        Ok(ran) => match reason(&ran) {
            why if apart::may_be_kept_in(&why) => Answer::KeptIn(why),
            why => Answer::Refused(why),
        },
        Err(Failed::Begin(why)) => Answer::Refused(why),
        // It was running, so what it did is not known.
        Err(Failed::Late(_)) => Answer::Unsure,
    }
}

/// The letter's number at the agent's side: the last line that was printed, if it is nothing else. So
/// it can become no option of a command, no way up in a path and no second word.
fn number(said: &str) -> Option<String> {
    let line = said.lines().next_back().filter(|line| line.len() <= LONGEST)?;
    let begins = line.starts_with(|c: char| c.is_ascii_alphanumeric());
    let is_plain = line.chars().all(|c| c.is_ascii_alphanumeric() || "._:-".contains(c));
    (begins && is_plain).then(|| line.to_owned())
}

/// Whether the letter of this number was opened. None where nobody could look.
pub fn opened(target: &Target, letter: &str) -> Option<bool> {
    let (program, words) = target.opened.split_first()?;
    let words = words.iter().map(|word| word.replace("{letter}", letter));
    let command: Vec<_> = [program.clone()].into_iter().chain(words).collect();
    match run(&command, "", OPENED).ok()?.code {
        Some(0) => Some(true),
        Some(1) => Some(false),
        _ => None,
    }
}

/// No list of names and no last word is longer than this.
const MOST_SAID: usize = 1 << 20;

enum Failed {
    Begin(String),
    Late(String),
}

fn reason(ran: &Ran) -> String {
    let said = |text: &str| {
        let mut lines = text.lines().rev().map(seen_in_a_line);
        lines.find(|line| !line.trim().is_empty())
    };
    let said = said(&ran.err).or_else(|| said(&ran.out));
    let said = said.unwrap_or_else(|| format!("it ended with {:?}", ran.code));
    said.trim().chars().take(200).collect()
}

fn run(command: &[String], input: &str, limit: Duration) -> Result<Ran, Failed> {
    let (program, arguments) =
        command.split_first().ok_or(Failed::Begin("no program is named".into()))?;
    let mut child = apart::command(program, arguments)
        .and_then(|mut command| {
            command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()
        })
        .map_err(|e| Failed::Begin(format!("{program}: {e}")))?;
    let mut stdin = child.stdin.take();
    let input = input.to_owned();
    thread::spawn(move || stdin.take().map(|mut pipe| pipe.write_all(input.as_bytes())));
    let (out, err) = (reader(child.stdout.take()), reader(child.stderr.take()));
    let began = Instant::now();
    let status = loop {
        match child.try_wait().map_err(|e| Failed::Late(e.to_string()))? {
            Some(status) => break status,
            None if began.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Failed::Late(format!("no answer after {} seconds", limit.as_secs())));
            }
            None => thread::sleep(Duration::from_millis(20)),
        }
    };
    let until = Instant::now() + LAST_WORDS;
    let text = |parts: Receiver<Vec<u8>>| {
        let left = || until.saturating_duration_since(Instant::now());
        let said: Vec<_> = std::iter::from_fn(|| parts.recv_timeout(left()).ok()).collect();
        String::from_utf8_lossy(&said.concat()).into_owned()
    };
    Ok(Ran { code: status.code(), out: text(out), err: text(err) })
}

fn reader(pipe: Option<impl Read + Send + 'static>) -> Receiver<Vec<u8>> {
    let (say, parts) = channel();
    thread::spawn(move || {
        let Some(mut pipe) = pipe else { return };
        let mut part = [0; 4096];
        let mut room = MOST_SAID;
        loop {
            match pipe.read(&mut part) {
                // It reads on when nobody listens any more, or there is no more room for it: a closed
                // line would end what still runs.
                Ok(length @ 1..) => {
                    let kept = length.min(room);
                    room -= kept;
                    if kept > 0 {
                        drop(say.send(part[..kept].to_vec()));
                    }
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                _ => return,
            }
        }
    });
    parts
}
