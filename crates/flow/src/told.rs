//! What is known of the last letter, for the menu. No word of it turns false by itself: it says by when
//! somebody had looked, and not how things stand.

use std::time::Duration;

/// So long after a letter somebody asks whether it was read; later only whoever opens the menu.
const PATIENCE: Duration = Duration::from_secs(5 * 60);
/// An agent that waits for letters opens them at once.
const FIRST: Duration = Duration::from_secs(2);
const SOON: Duration = Duration::from_secs(5);
const LATER: Duration = Duration::from_secs(20);

/// How long to wait until the next question, so long after the letter was taken. None: no more.
pub fn next_look(since: Duration) -> Option<Duration> {
    let left = PATIENCE.checked_sub(since).filter(|left| !left.is_zero())?;
    let wait = if since < FIRST {
        FIRST - since
    } else if since < Duration::from_secs(60) {
        SOON
    } else {
        LATER
    };
    Some(wait.min(left))
}

/// What became of it.
pub(crate) enum Fate {
    Refused,
    /// It may have gone or not.
    Unsure,
    Taken,
    NotReadBy(String),
    ReadBy(String),
}

pub(crate) struct Told {
    pub picture: u64,
    pub target: usize,
    /// As it was shown.
    pub name: String,
    /// When, as the clock of the person says it.
    pub at: String,
    /// The letter's number at the agent's side, as long as it may be asked for.
    pub number: Option<String>,
    pub fate: Fate,
    /// Nobody asks by themselves any more, so nothing is said of it any more either.
    pub is_over: bool,
}

impl Told {
    pub fn line(&self) -> String {
        let (name, at) = (&self.name, &self.at);
        match &self.fate {
            Fate::Refused => format!("{name} was not told at {at}"),
            Fate::Unsure => format!("Nobody knows whether {name} was told at {at}"),
            Fate::Taken => format!("Told {name} at {at}"),
            Fate::NotReadBy(by) => format!("Told {name} at {at}, not read by {by}"),
            Fate::ReadBy(by) => format!("Told {name} at {at}, read by {by}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_asked_often_at_first_and_never_after_five_minutes() {
        let mut since = Duration::ZERO;
        let mut looks = Vec::new();
        while let Some(wait) = next_look(since) {
            since += wait;
            looks.push(since.as_secs());
        }
        assert_eq!(looks[..4], [2, 7, 12, 17]);
        assert_eq!(looks.iter().filter(|at| **at <= 62).count(), 13);
        assert_eq!(looks[looks.len() - 2..], [282, 300]);
        assert_eq!(next_look(Duration::from_secs(301)), None);
    }
}
