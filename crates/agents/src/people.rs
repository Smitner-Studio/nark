//! Who is there.

use crate::Target;
use seen::{is_unseen, seen_in_a_line};
use serde_json::Value;

/// One agent that is up now.
#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub name: String,
    /// Tells two of the same name apart; it changes when an agent starts anew.
    pub reference: String,
    /// The name the owner reads.
    pub shown: String,
    /// Whether a file on this machine can be opened where it runs.
    pub reachable: bool,
    /// The place of the [`Target`] that tells them.
    pub target: usize,
}

impl Person {
    /// The one agent of a target that has no list.
    pub(crate) fn only(name: &str, target: usize) -> Person {
        let (name, shown) = (name.to_owned(), name.to_owned());
        Person { name, reference: String::new(), shown, reachable: true, target }
    }

    /// The name to show among `all`. Where another one reads the same, each says more of itself.
    pub fn name_among(&self, all: &[Person]) -> String {
        let alike = || all.iter().filter(|p| *p != self && reads_as(&p.shown, &self.shown));
        let mut name = seen_in_a_line(&self.shown);
        if alike().next().is_none() {
            return name;
        }
        if !self.reference.is_empty() {
            name += &format!(" [{}]", seen_in_a_line(&self.reference));
        }
        let same = |p: &Person| reads_as(&p.reference, &self.reference);
        if self.reference.is_empty() || alike().any(same) {
            name += &format!(", entry {}", self.target + 1);
        }
        name
    }

    pub fn address(&self) -> String {
        if self.reference.is_empty() {
            return self.name.clone();
        }
        format!("{} [{}]", self.name, self.reference)
    }
}

/// Whether two names are the same to somebody who reads them quickly.
pub(crate) fn reads_as(a: &str, b: &str) -> bool {
    let plain = |name: &str| {
        let letters = name.chars().filter(|c| !c.is_whitespace() && !is_unseen(*c));
        letters.collect::<String>().to_lowercase()
    };
    plain(a) == plain(b)
}

/// A longer one would leave no room for the others, nor for the picture under them.
const LONGEST: usize = 100;

/// Whether a program gets just what a person reads: nothing in it that nobody sees, and it does not
/// look like one of the program's own options.
fn is_plain(word: &str) -> bool {
    word.chars().count() <= LONGEST && seen_in_a_line(word) == word && !word.starts_with('-')
}

/// The list as `ask` prints it. None if that is not a list: the last one then stays.
pub fn parse(text: &str, target: &Target) -> Option<Vec<Person>> {
    let Value::Array(rows) = serde_json::from_str(text).ok()? else { return None };
    let person = |row: &Value| {
        let word = |key: &str| row.get(key)?.as_str().filter(|word| !word.is_empty());
        let word = |key: &str| word(key).filter(|word| is_plain(word));
        let (name, reference, host) = (word("name")?, word("ref")?, word("host")?);
        let itself = row.get("self").and_then(Value::as_bool).unwrap_or(false);
        (!itself && !target.leaves_out(name)).then(|| Person {
            name: name.into(),
            reference: reference.into(),
            shown: target.shown(name).into(),
            reachable: target.here.iter().any(|here| here == host),
            target: target.place,
        })
    };
    let mut people: Vec<_> = rows.iter().filter_map(person).collect();
    people.sort_by_key(|p| (!p.reachable, p.shown.to_lowercase(), p.reference.clone()));
    Some(people)
}
