//! What is kept on this machine: the pictures that were sent, for seven days, and who was sent to
//! last. Only the owner's account can read any of it.

use crate::letter::MEDIA_TYPE;
use agents::{Attachment, Person, Target};
use serde_json::{Value, json};
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DAYS_KEPT: u64 = 7;
const FOLDER: &str = "letter-";
/// The one picture for people, with the comments beside it, for a command that wants it.
pub const MARKED: &str = "marked.png";

/// The app's own folder.
#[derive(Clone, Debug)]
pub struct Store {
    home: PathBuf,
}

impl Store {
    pub fn new(home: PathBuf) -> Store {
        Store { home }
    }

    fn sent(&self) -> PathBuf {
        self.home.join("sent")
    }

    /// Puts what goes along with one letter into a folder of its own: the raw picture, what `data`
    /// says about it, and the marked one if there is one.
    pub fn keep(
        &self,
        picture: &[u8],
        data: &Value,
        marked: Option<&[u8]>,
    ) -> io::Result<Vec<Attachment>> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
        private_folder(&self.sent())?;
        let folder = self.sent().join(format!("{FOLDER}{now}"));
        private_folder(&folder)?;
        let attach = |name: &str, media_type: &str, bytes: &[u8]| -> io::Result<_> {
            let path = folder.join(name);
            private_file(&path, bytes)?;
            Ok(Attachment { name: name.into(), media_type: media_type.into(), path })
        };
        let mut kept = vec![
            attach("picture.png", "image/png", picture)?,
            attach("marks.json", MEDIA_TYPE, format!("{data:#}\n").as_bytes())?,
        ];
        if let Some(marked) = marked {
            kept.push(attach(MARKED, "image/png", marked)?);
        }
        Ok(kept)
    }

    /// Deletes what was sent more than seven days before `now`; says how many letters that were. One
    /// that cannot be deleted keeps no other, and is told at the end.
    pub fn clean(&self, now: SystemTime) -> io::Result<usize> {
        let entries = match fs::read_dir(self.sent()) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(e),
        };
        let (mut gone, mut wrong) = (0, None);
        for entry in entries {
            match entry.and_then(|entry| clear(&entry, now)) {
                Ok(cleared) => gone += usize::from(cleared),
                Err(e) => wrong = Some(e),
            }
        }
        wrong.map_or(Ok(gone), Err)
    }

    /// Who was sent to last, if the entry they were on is one of `targets` now.
    pub fn memory(&self, targets: &[Target]) -> Memory {
        let text = fs::read_to_string(self.home.join("last-sent.json")).unwrap_or_default();
        Memory::parse(&text, targets)
    }

    /// `targets` are those that were loaded when it was sent, whatever the file says by now.
    pub fn save(&self, memory: &Memory, targets: &[Target]) -> io::Result<()> {
        private_folder(&self.home)?;
        let (new, file) = (self.home.join("last-sent.new"), self.home.join("last-sent.json"));
        let _ = fs::remove_file(&new);
        private_file(&new, memory.text(targets).as_bytes())?;
        fs::rename(new, file)
    }
}

/// Whether this was a letter of ours, and old enough to go.
fn clear(entry: &fs::DirEntry, now: SystemTime) -> io::Result<bool> {
    // Of the entry itself: a link is never followed.
    let about = entry.metadata()?;
    let age = now.duration_since(about.modified()?).unwrap_or_default();
    if age <= Duration::from_secs(DAYS_KEPT * 24 * 3600) {
        return Ok(false);
    }
    let name = entry.file_name();
    let name = name.to_str().unwrap_or_default();
    let number = |rest: &str| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit());
    if about.is_dir() && name.strip_prefix(FOLDER).is_some_and(number) {
        fs::remove_dir_all(entry.path())?;
    } else {
        return Ok(false);
    }
    Ok(true)
}

fn private_folder(folder: &Path) -> io::Result<()> {
    fs::DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700))
}

fn private_file(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut out = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(file)?;
    out.write_all(bytes)
}

#[derive(Clone, Debug, PartialEq)]
enum Entry {
    /// Its place among those that are loaded.
    At(usize),
    /// None of them, and the fingerprint it had.
    Gone(String),
}

#[derive(Clone, Debug, PartialEq)]
struct Known {
    name: String,
    reference: String,
    /// Somebody of the same name on another one is somebody else.
    entry: Entry,
}

/// Who was sent to last, and nothing about when or with which program in front.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memory(Option<Known>);

impl Memory {
    fn parse(text: &str, targets: &[Target]) -> Memory {
        let all: Value = serde_json::from_str(text).unwrap_or_default();
        let word = |key: &str| Some(all.get("last")?.get(key)?.as_str()?.to_owned());
        let place = |entry: &str| targets.iter().position(|target| target.fingerprint() == entry);
        let entry = match word("entry") {
            // Not by its place: a changed file may have somebody else of that name there.
            Some(entry) => place(&entry).map_or(Entry::Gone(entry), Entry::At),
            // From when the file held one entry only.
            None if targets.len() == 1 => Entry::At(0),
            None => Entry::Gone(String::new()),
        };
        let known = |entry| Some(Known { name: word("name")?, reference: word("ref")?, entry });
        Memory(known(entry))
    }

    /// Nobody was ever sent to. It is something else that the one from last time is not there.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    fn text(&self, targets: &[Target]) -> String {
        let last = self.0.as_ref().map(|known| {
            let entry = match &known.entry {
                Entry::At(place) => targets.get(*place).map(Target::fingerprint),
                Entry::Gone(entry) => Some(entry.clone()),
            };
            let entry = entry.unwrap_or_default();
            json!({ "name": known.name, "ref": known.reference, "entry": entry })
        });
        json!({ "last": last }).to_string()
    }

    /// Only somebody who is on the same list now and can open a picture; of two with the same name
    /// only the very one from last time.
    pub fn likeliest(&self, people: &[Person]) -> Option<Person> {
        let known = self.0.as_ref()?;
        let is_theirs = |p: &Person| p.name == known.name && known.entry == Entry::At(p.target);
        let mut same = people.iter().filter(|p| p.reachable && is_theirs(p));
        let exact = same.clone().find(|p| p.reference == known.reference);
        exact.or_else(|| same.next().filter(|_| same.next().is_none())).cloned()
    }

    pub(crate) fn remember(&mut self, person: &Person) {
        let (name, reference) = (person.name.clone(), person.reference.clone());
        self.0 = Some(Known { name, reference, entry: Entry::At(person.target) });
    }
}
