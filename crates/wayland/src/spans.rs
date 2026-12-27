//! How long the person waits, one line for each step, if whoever pressed the key has put its moment into
//! NARK_KEY_AT, in nanoseconds since 1970. `task spans` does; otherwise nothing is said.

use std::env::var;
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn key() -> Option<SystemTime> {
    static KEY: OnceLock<Option<SystemTime>> = OnceLock::new();
    let read = || Some(UNIX_EPOCH + Duration::from_nanos(var("NARK_KEY_AT").ok()?.parse().ok()?));
    *KEY.get_or_init(read)
}

/// From the key until now, with the start of this program in it.
pub fn since_key(step: &str) {
    if let Some(took) = key().and_then(|key| key.elapsed().ok()) {
        eprintln!("{}", flow::span(step, took));
    }
}

pub fn since(step: &str, began: Instant) {
    if key().is_some() {
        eprintln!("{}", flow::span(step, began.elapsed()));
    }
}
