//! The one small file that says how this machine reaches its agents.

use crate::people::reads_as;
use serde_json::Value;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::slice::from_ref;

/// One entry of the file: who can be told, and the one command that tells them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Target {
    /// Which entry it is, from 0.
    pub place: usize,
    /// The program and its arguments that print the list. Empty where there is only `agent`.
    pub ask: Vec<String>,
    /// The one who is told where no list is asked for, by the name to show.
    pub agent: Option<String>,
    /// The program and its arguments that send a letter, read from standard input. `{to}` stands
    /// for the exact row that was picked, and `{picture.png}` for the path of the attachment with
    /// that name.
    pub send: Vec<String>,
    /// The program and its arguments that say whether a letter was opened: 0 is yes, 1 is not yet, and
    /// anything else that nobody could look. `{letter}` stands for the last line that `send` printed.
    pub opened: Vec<String>,
    /// The machines, by the list's names, on which a file kept here can be opened.
    pub here: Vec<String>,
    /// Names that are not offered; one that ends in `*` stands for all that begin so.
    pub leave_out: Vec<String>,
    /// The name on the list that is offered while nobody was told before.
    pub first: Option<String>,
    /// Name on the list, name to show.
    pub call: Vec<(String, String)>,
}

/// The whole file: one entry, or a list of them.
pub fn read(text: &str) -> Result<Vec<Target>, String> {
    let all: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let entries = all.as_array().map_or(from_ref(&all), Vec::as_slice);
    let entry = |(place, entry): (usize, &Value)| {
        Target::of(entry, place).map_err(|why| match entries.len() {
            1 => why,
            _ => format!("entry {}: {why}", place + 1),
        })
    };
    let targets = entries.iter().enumerate().map(entry).collect::<Result<Vec<_>, _>>()?;
    if targets.is_empty() {
        return Err("it names no agent".into());
    }
    let names: Vec<_> = targets.iter().filter_map(|target| target.agent.as_ref()).collect();
    // The button could not say which of the two gets the picture.
    let is_second = |i: usize, name: &str| names[..i].iter().any(|before| reads_as(before, name));
    match names.iter().enumerate().find(|(i, name)| is_second(*i, name)) {
        Some((_, name)) => Err(format!("two are called {name}")),
        None => Ok(targets),
    }
}

/// The name in `{name}`, where a word of a command is that and nothing else.
pub(crate) fn blank(word: &str) -> Option<&str> {
    word.strip_prefix('{')?.strip_suffix('}')
}

impl Target {
    fn of(all: &Value, place: usize) -> Result<Target, String> {
        let list = |key: &str| -> Result<Vec<String>, String> {
            let Some(value) = all.get(key) else { return Ok(Vec::new()) };
            let words = value.as_array().ok_or(format!("{key} is not a list"))?;
            let word = |v: &Value| v.as_str().map(str::to_owned);
            words.iter().map(word).collect::<Option<_>>().ok_or(format!("{key} holds no words"))
        };
        let name = |key: &str| all.get(key).and_then(Value::as_str).map(str::to_owned);
        let agent = name("agent").filter(|name| !name.trim().is_empty());
        let call = all.get("call").and_then(Value::as_object).into_iter().flatten();
        let target = Target {
            place,
            ask: list("ask")?,
            send: list("send")?,
            opened: list("opened")?,
            here: list("here")?,
            leave_out: list("leave_out")?,
            first: name("first").or_else(|| agent.clone()),
            agent,
            call: call
                .filter_map(|(name, shown)| Some((name.clone(), shown.as_str()?.to_owned())))
                .collect(),
        };
        let names_it = target.opened.iter().skip(1).any(|word| word.contains("{letter}"));
        if !target.opened.is_empty() && !names_it {
            return Err("opened names no {letter}".into());
        }
        if target.ask.is_empty() {
            if target.agent.is_none() {
                return Err("it names no agent".into());
            }
            if target.send.is_empty() {
                return Err("send is missing".into());
            }
            return Ok(target);
        }
        if !target.send.iter().skip(1).any(|word| word == "{to}") {
            return Err("send names no {to}".into());
        }
        Ok(target)
    }

    /// Whether its command wants the attachment of this name.
    pub fn wants(&self, name: &str) -> bool {
        self.send.iter().any(|word| blank(word) == Some(name))
    }

    /// The same as long as the entry reaches the same ones by the same commands, wherever it stands
    /// in the file. Another version of Nark may give another.
    pub fn fingerprint(&self) -> String {
        let mut hasher = DefaultHasher::new();
        (&self.ask, &self.agent, &self.send).hash(&mut hasher);
        format!("{:016x}", hasher.finish())
    }

    pub(crate) fn leaves_out(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        self.leave_out.iter().map(|out| out.to_lowercase()).any(|out| match out.strip_suffix('*') {
            Some(beginning) => name.starts_with(beginning),
            None => name == out,
        })
    }

    pub(crate) fn shown<'a>(&'a self, name: &'a str) -> &'a str {
        self.call.iter().find(|(from, _)| from == name).map_or(name, |(_, to)| to)
    }
}
