//! ~/Library/Logs/Nark.log: how long things took, and nothing else.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

const MOST: u64 = 200_000;

/// Adds a line, on a thread of its own: writing must not cost what it measures.
pub fn line(text: &str) {
    let text = format!("{text}\n");
    std::thread::spawn(move || {
        let Some(home) = std::env::var_os("HOME") else { return };
        let file = PathBuf::from(home).join("Library/Logs/Nark.log");
        if fs::metadata(&file).is_ok_and(|about| about.len() > MOST) {
            let _ = fs::remove_file(&file);
        }
        // A lost line is no reason to bother anybody.
        if let Ok(mut out) = OpenOptions::new().create(true).append(true).open(file) {
            let _ = out.write_all(text.as_bytes());
        }
    });
}
