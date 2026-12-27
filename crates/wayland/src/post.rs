//! Telling an agent: who stands in agents.json, the letter, and what became of it.

use crate::notice;
use crate::spans;
use agents::{Answer, Letter, Person, Target};
use flow::{Do, Flow, Forget, Input, MARKED, Store};
use serde_json::Value;
use std::env::var_os;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Instant, SystemTime};

pub struct Post {
    pub targets: Vec<Target>,
    store: Store,
}

/// A letter, before it is on its way.
pub struct Ready {
    pub to: Person,
    pub text: String,
    pub data: Value,
    /// The part of the screen that goes along, with nothing drawn on it.
    pub raw: Vec<u8>,
    /// The one with the comments beside it, for a command that wants it.
    pub marked: Vec<u8>,
    /// When the person was done.
    pub ended: Instant,
}

impl Post {
    /// Without an agents.json nobody can be told, and that is all. What is wrong with one is said before
    /// the person has written anything.
    pub fn look() -> Result<Post, String> {
        let file = folder("XDG_CONFIG_HOME", ".config")?.join("agents.json");
        let wrong = |why: String| format!("{}: {why}", file.display());
        let targets = match std::fs::read_to_string(&file) {
            Ok(text) => agents::read(&text).map_err(wrong)?,
            Err(why) if why.kind() == ErrorKind::NotFound => Vec::new(),
            Err(why) => return Err(wrong(why.to_string())),
        };
        let store = Store::new(folder("XDG_STATE_HOME", ".local/state")?);
        // At each start, whether anybody is told this time or not.
        if let Err(why) = store.clean(SystemTime::now()) {
            eprintln!("nark-linux: old letters stay: {why}");
        }
        Ok(Post { targets, store })
    }

    /// For a picture that is nobody's business.
    pub fn nobody() -> Post {
        Post { targets: Vec::new(), store: Store::new(PathBuf::from("/nowhere")) }
    }

    /// One that knows who can be told, and who was last.
    pub fn flow(&self) -> Flow {
        let first = |target: &Target| Some((target.place, target.first.clone()?));
        let first = self.targets.iter().find_map(first);
        Flow::new(!self.targets.is_empty(), first, self.store.memory(&self.targets))
    }

    /// Sends it, says what becomes of it, and stays until somebody has opened it, for five minutes at
    /// most. An error is the sentence that says why nobody was told. What went `wrong` beside it is said in
    /// the same notice, and that one stays.
    pub fn send(
        &self,
        letter: Ready,
        flow: &mut Flow,
        copied: bool,
        wrong: &str,
    ) -> Result<(), String> {
        let besides = |words: &str| match wrong {
            "" => words.to_owned(),
            wrong => format!("{} Besides, {wrong}", ended_with_a_stop(words)),
        };
        let picture = flow.picture();
        flow.on(Input::Copied { picture, done: copied });
        // This program ends, so there is no picture that could be opened again, and no word may say so.
        flow.on(Input::Forget(Forget::One(picture)));
        let ended = letter.ended;
        let answer = self.hand_over(letter);
        spans::since("sent", ended);
        let (mut shown, mut asks) = (None, None);
        for act in flow.on(Input::Sent { picture, answer, at: clock() }) {
            match act {
                Do::Told(words) => {
                    shown = say(&besides(&words), None).filter(|_| wrong.is_empty());
                }
                Do::NotTold(why, _) => return Err(besides(&why)),
                Do::AskFor { target, letter, .. } => asks = Some((target, letter)),
                _ => {}
            }
        }
        if let Err(why) = self.store.save(flow.memory(), &self.targets) {
            eprintln!("nark-linux: who was told last is not kept: {why}");
        }
        let Some((target, number)) = asks else { return Ok(()) };
        let told = Instant::now();
        while let Some(wait) = flow::next_look(told.elapsed()) {
            sleep(wait);
            let opened = agents::opened(&self.targets[target], &number);
            for act in flow.on(Input::Opened { picture, opened, at: clock() }) {
                if let Do::Say(words) = act {
                    say(&words, shown);
                }
            }
            if flow.waits_for() != Some(picture) {
                return Ok(());
            }
        }
        for act in flow.on(Input::AskedEnough(picture)) {
            if let Do::NotRead(words, _) = act {
                say(&words, shown);
            }
        }
        Ok(())
    }

    fn hand_over(&self, letter: Ready) -> Answer {
        let Ready { to, text, data, raw, marked, .. } = letter;
        let target = &self.targets[to.target];
        match self.store.keep(&raw, &data, target.wants(MARKED).then_some(&marked)) {
            Ok(attachments) => agents::send(target, &to, &Letter { text, attachments }),
            Err(why) => Answer::Refused(format!("the files: {why}")),
        }
    }
}

fn ended_with_a_stop(words: &str) -> String {
    format!("{}.", words.trim_end_matches('.'))
}

/// The picture is on the clipboard, and that is all.
pub fn nobody_told(flow: &mut Flow) {
    let picture = flow.picture();
    for act in flow.on(Input::Copied { picture, done: true }) {
        if let Do::Say(words) = act {
            say(&words, None);
        }
    }
}

/// Where the desk shows no notices the words are printed.
fn say(words: &str, instead: Option<u32>) -> Option<u32> {
    let shown = notice::show(words, instead);
    if shown.is_none() {
        eprintln!("nark-linux: {words}");
    }
    shown
}

fn clock() -> String {
    jiff::Zoned::now().strftime("%H:%M").to_string()
}

/// Nark's own folder in one of those that every desk has.
pub fn folder(name: &str, usual: &str) -> Result<PathBuf, String> {
    let named = var_os(name).map(PathBuf::from).filter(|folder| folder.is_absolute());
    let at_home = || Some(Path::new(&var_os("HOME")?).join(usual));
    let folder = named.or_else(at_home).ok_or("this person has no home folder")?;
    Ok(folder.join("nark"))
}
