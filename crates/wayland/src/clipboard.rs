//! The finished picture on the clipboard, or words of a comment. On Wayland whoever copies has to stay and
//! hand it out, and we are gone soon. `wl-copy` of wl-clipboard is made for this: it goes on by itself
//! when we are gone, until somebody else copies. Where a desk lets only the program with the
//! keyboard copy, it opens a small window of its own for that moment.

use marks::{Picture, Rect};
use std::env::var_os;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{JoinHandle, sleep, spawn};
use std::time::Duration;

/// So long, in steps, it may take until the desk has it.
const STEP: Duration = Duration::from_millis(20);
const STEPS: usize = 250;

/// Asked before the person has written anything.
pub fn is_there() -> Result<(), String> {
    let asked = Command::new("wl-copy").arg("--version").output();
    asked.map(drop).map_err(|why| format!("wl-copy of wl-clipboard is needed: {why}"))
}

/// What was marked and has no words, or that nothing more comes.
pub type Bare = Option<(Arc<Picture>, Rect)>;

/// Copies what was marked while the hand is still there, beside it and one after the other. What goes
/// wrong with it is not said: at the end it is copied once more.
pub struct Ahead {
    to: Sender<Bare>,
    copying: JoinHandle<Option<Vec<u8>>>,
}

impl Ahead {
    pub fn begin() -> Ahead {
        let (to, wanted) = channel();
        Ahead { to, copying: spawn(move || copy_each(&wanted)) }
    }

    pub fn hand(&self) -> Sender<Bare> {
        self.to.clone()
    }

    /// The last one it has copied. After this nothing of it can come over what is copied then.
    pub fn end(self) -> Option<Vec<u8>> {
        let _ = self.to.send(None);
        self.copying.join().ok().flatten()
    }
}

fn copy_each(wanted: &Receiver<Bare>) -> Option<Vec<u8>> {
    let (mut last, mut is_over) = (None, false);
    while !is_over {
        let Ok(Some(mut newest)) = wanted.recv() else { break };
        for newer in wanted.try_iter() {
            match newer {
                Some(newer) => newest = newer,
                None => is_over = true,
            }
        }
        let (picture, crop) = newest;
        let png = marks::render(&picture, &[], crop).png();
        if hand_over("image/png", &png).is_ok() {
            last = Some(png);
        }
    }
    last
}

/// What cannot be copied is not lost: it is kept where only this person gets, until they log out.
pub fn copy(png: &[u8]) -> Result<(), String> {
    let Err(why) = hand_over("image/png", png) else { return Ok(()) };
    let kept = runtime_folder().join(format!("nark-{}.png", std::process::id()));
    let private = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&kept);
    match private.and_then(|mut file| file.write_all(png)) {
        Ok(()) => Err(format!("{why}; until you log out the picture is {}", kept.display())),
        Err(other) => Err(format!("{why}, and the picture could not be kept: {other}")),
    }
}

pub fn copy_words(words: &str) -> Result<(), String> {
    hand_over("text/plain", words.as_bytes())
}

fn hand_over(kind: &str, what: &[u8]) -> Result<(), String> {
    let mut copy = Command::new("wl-copy")
        .args(["--type", kind])
        // It writes what it gets into a file first, and before 2.3 that stays as long as the
        // picture is on the clipboard. This folder is in memory.
        .env("TMPDIR", runtime_folder())
        .stdin(Stdio::piped())
        // The part of it that stays would hold them open.
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|why| format!("wl-copy does not start: {why}"))?;
    let given = copy.stdin.take().expect("it was asked for").write_all(what);
    let took = waited(&mut copy);
    if !took {
        let _ = copy.kill();
    }
    let _ = copy.wait();
    if given.is_ok() && took { Ok(()) } else { Err("the clipboard did not take it".into()) }
}

/// Whether it says in time that the desk has it.
fn waited(copy: &mut Child) -> bool {
    for _ in 0..STEPS {
        match copy.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => sleep(STEP),
            Err(_) => return false,
        }
    }
    false
}

fn runtime_folder() -> PathBuf {
    var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from)
}
