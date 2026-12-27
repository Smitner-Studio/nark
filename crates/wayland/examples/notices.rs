//! `notices`: plays the one who shows the notices of a desk, on this bus, and prints a line for each:
//! which one it takes the place of, and its words.

use std::collections::HashMap;
use zbus::zvariant::OwnedValue;
use zbus::{connection, interface};

struct Notices {
    shown: u32,
}

#[interface(name = "org.freedesktop.Notifications")]
impl Notices {
    // The call has them all.
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &mut self,
        who: &str,
        instead: u32,
        _icon: &str,
        title: &str,
        words: &str,
        _actions: Vec<String>,
        _hints: HashMap<String, OwnedValue>,
        _time: i32,
    ) -> u32 {
        println!("{instead} {who}, {title}: {words}");
        if instead > 0 {
            return instead;
        }
        self.shown += 1;
        self.shown
    }
}

async fn play() -> zbus::Result<()> {
    let desk = connection::Builder::session()?.name("org.freedesktop.Notifications")?;
    let path = "/org/freedesktop/Notifications";
    let _bus = desk.serve_at(path, Notices { shown: 0 })?.build().await?;
    println!("ready");
    std::future::pending().await
}

fn main() -> zbus::Result<()> {
    zbus::block_on(play())
}
