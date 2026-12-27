//! `portal FILE [no | less | slow]`: plays the desktop portal on this bus, for pictures of the screen, and with
//! `less` for somebody who wants less motion. The
//! real one asks a person the first time, and a desk without a monitor has none. This one is not
//! that question answered: it says yes to everybody, or with `no` to nobody, or `slow` after two seconds, and proves nothing
//! about a real portal. FILE is where it lays the picture, as the portal of wlroots does.

use std::collections::HashMap;
use std::process::Command;
use zbus::message::Header;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{Connection, connection, fdo, interface};

const DESK: &str = "/org/freedesktop/portal/desktop";

struct Portal {
    file: String,
    refuses: bool,
    is_slow: bool,
}

fn failed(why: &str) -> fdo::Error {
    fdo::Error::Failed(why.into())
}

#[interface(name = "org.freedesktop.portal.Screenshot")]
impl Portal {
    async fn screenshot(
        &self,
        _window: &str,
        options: HashMap<String, OwnedValue>,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] bus: &Connection,
    ) -> fdo::Result<OwnedObjectPath> {
        println!("asked");
        let caller = header.sender().ok_or_else(|| failed("nobody asks"))?.to_owned();
        let token = options.get("handle_token").and_then(|token| token.downcast_ref::<&str>().ok());
        let token = token.ok_or_else(|| failed("no handle_token"))?;
        let name = caller.trim_start_matches(':').replace('.', "_");
        let request = format!("{DESK}/request/{name}/{token}");
        if self.is_slow {
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
        let mut results = HashMap::new();
        if !self.refuses {
            let took = Command::new("grim").args(["--", &self.file]).status();
            if !took.is_ok_and(|status| status.success()) {
                return Err(failed("grim takes no picture"));
            }
            let uri = format!("file://{}", self.file.replace(' ', "%20"));
            results.insert("uri", Value::from(uri));
        }
        let answer = (u32::from(self.refuses), results);
        let interface = "org.freedesktop.portal.Request";
        bus.emit_signal(Some(caller), request.as_str(), interface, "Response", &answer).await?;
        OwnedObjectPath::try_from(request).map_err(|_| failed("a bad handle_token"))
    }

    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        2
    }
}

struct Settings;

#[interface(name = "org.freedesktop.portal.Settings")]
impl Settings {
    fn read(&self, namespace: &str, key: &str) -> fdo::Result<OwnedValue> {
        println!("asked for {namespace} {key}");
        match key {
            "reduced-motion" => Ok(OwnedValue::from(1_u32)),
            _ => Err(failed("nobody knows")),
        }
    }

    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        2
    }
}

async fn play(portal: Portal, less: bool) -> zbus::Result<()> {
    let desk = connection::Builder::session()?.name("org.freedesktop.portal.Desktop")?;
    let bus = desk.serve_at(DESK, portal)?.build().await?;
    if less {
        bus.object_server().at(DESK, Settings).await?;
    }
    println!("ready");
    std::future::pending().await
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (file, how) = match &args[..] {
        [file] => (file.clone(), ""),
        [file, how] if ["no", "less", "slow"].contains(&how.as_str()) => {
            (file.clone(), how.as_str())
        }
        _ => return Err("portal FILE [no | less | slow]".into()),
    };
    Ok(zbus::block_on(play(
        Portal { file, refuses: how == "no", is_slow: how == "slow" },
        how == "less",
    ))?)
}
