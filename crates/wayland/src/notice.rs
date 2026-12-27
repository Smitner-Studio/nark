//! A few words from the desk itself. Whoever has started this with a key sees nothing of what it prints.

use std::collections::HashMap;
use zbus::Connection;
use zbus::zvariant::Value;

const WHO: &str = "org.freedesktop.Notifications";

/// Shows these words, in the place of the notice with this number if there is one. The number of the
/// new one; None where the desk shows no notices.
pub fn show(words: &str, instead: Option<u32>) -> Option<u32> {
    gpui::block_on(ask(words, instead.unwrap_or(0))).ok()
}

async fn ask(words: &str, instead: u32) -> zbus::Result<u32> {
    let bus = Connection::session().await?;
    // In these words a desk may take signs for markup.
    let words = words.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let (actions, hints) = (Vec::<&str>::new(), HashMap::<&str, Value>::new());
    let notice = ("Nark", instead, "", "Nark", words.as_str(), actions, hints, -1_i32);
    let path = "/org/freedesktop/Notifications";
    let answer = bus.call_method(Some(WHO), path, Some(WHO), "Notify", &notice).await?;
    answer.body().deserialize()
}
