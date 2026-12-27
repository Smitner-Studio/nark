//! How many pictures this person has finished here: the keys are named on the layer for the first ones.

use crate::post::folder;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;

const FIRST: u64 = 3;

fn file() -> Option<PathBuf> {
    Some(folder("XDG_STATE_HOME", ".local/state").ok()?.join("count.txt"))
}

fn count() -> u64 {
    let text = file().and_then(|file| fs::read_to_string(file).ok());
    text.and_then(|text| text.trim().parse().ok()).unwrap_or(0)
}

pub fn is_new() -> bool {
    count() < FIRST
}

/// A lost count is no reason to bother anybody.
pub fn count_one() {
    let (Some(file), count) = (file(), count()) else { return };
    if count < FIRST {
        // What is told to agents is kept there as well, so the folder is this person's alone.
        let _ = file.parent().map(|to| DirBuilder::new().recursive(true).mode(0o700).create(to));
        let out = OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(file);
        let _ = out.and_then(|mut out| writeln!(out, "{}", count + 1));
    }
}
