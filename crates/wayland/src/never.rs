//! The programs that must never be in a picture. The person writes them into a file, and while a window of
//! one of them can be seen there is none. Whatever cannot be read, or is not said, counts as seen. Window
//! titles are never read, only which program a window belongs to.

use crate::post::folder;
use serde_json::{Deserializer, Value};
use std::env::var;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;

/// A desk that says nothing for so long says nothing.
const TOO_LONG: Duration = Duration::from_millis(500);

/// So long a workspace that is left may still slide away, where the desk does not say how long.
const TO_BE_SAFE: Duration = Duration::from_secs(1);

/// And a little more, for the picture that is just being drawn.
const ONE_MORE: Duration = Duration::from_millis(50);

/// A window that is there.
#[derive(Debug, PartialEq)]
struct Window {
    /// As the program calls itself, now and when it came.
    names: [String; 2],
    /// It is on a screen now, be it behind another one or only as a tab.
    seen: bool,
}

/// What the desk says.
#[derive(Debug, PartialEq)]
struct Sight {
    windows: Vec<Window>,
    /// After this time nothing is seen any more of a window that has gone to where nobody looks.
    settles: Duration,
}

/// Before the picture. A workspace that has just been left is still drawn while it slides away, and the desk
/// says already that nobody sees it. So if a program of the list is on one, that is waited out.
pub fn settle() -> Result<(), String> {
    let list = list()?;
    if list.is_empty() {
        return Ok(());
    }
    let sight = look()?;
    none_is_seen(&sight.windows, &list)?;
    // None of them is seen, so whatever is there of them may have gone just now.
    if sight.windows.iter().any(|window| may_be_one(window, &list).is_some()) {
        sleep(sight.settles);
        return none_is_seen(&look()?.windows, &list);
    }
    Ok(())
}

/// Whether there may be a picture now, or else the sentence that says why not. Without a list nobody
/// is asked.
pub fn may_be_taken() -> Result<(), String> {
    let list = list()?;
    if list.is_empty() {
        return Ok(());
    }
    none_is_seen(&look()?.windows, &list)
}

fn none_is_seen(windows: &[Window], list: &[String]) -> Result<(), String> {
    let mut seen = windows.iter().filter(|window| window.seen);
    match seen.find_map(|window| may_be_one(window, list)) {
        Some(Who::One(name)) => Err(format!(
            "No picture: {name} can be seen. Hide it or close its window first, and wait until it is gone from \
             the screen."
        )),
        Some(Who::Nameless) => Err(
            "No picture: a window can be seen that does not say which program it belongs to, so it might be one \
             on your list."
                .into(),
        ),
        None => Ok(()),
    }
}

fn look() -> Result<Sight, String> {
    sight().map_err(|why| {
        format!(
            "No picture: {why}, so one of the programs on your list might be in it. The list is {}.",
            shown(&file())
        )
    })
}

/// What there is to put on the list: the programs that have a window, one in each line.
pub fn programs() -> Result<String, String> {
    let (list, windows) = (list()?, sight()?.windows);
    let mut names: Vec<_> = windows.iter().map(|window| window.names[0].as_str()).collect();
    names.sort_unstable();
    names.dedup();
    names.retain(|name| !name.is_empty());
    let line = |name: &&str| {
        let is_on = list.iter().any(|one| is_one(name, one));
        format!("{name}{}\n", if is_on { "  (never in a picture)" } else { "" })
    };
    let lines: String = names.iter().map(line).collect();
    Ok(format!("{lines}The list is {}, with one program in each line.", shown(&file())))
}

fn file() -> Result<PathBuf, String> {
    Ok(folder("XDG_CONFIG_HOME", ".config")?.join("never-with.txt"))
}

fn shown(file: &Result<PathBuf, String>) -> String {
    file.as_ref().map_or_else(String::clone, |file| file.display().to_string())
}

fn list() -> Result<Vec<String>, String> {
    list_in(&file()?)
}

fn list_in(file: &Path) -> Result<Vec<String>, String> {
    // A link that leads nowhere is a list that is lost, be it the file or a folder above it.
    let is_lost = || file.ancestors().any(|part| part.is_symlink() && !part.exists());
    match std::fs::read_to_string(file) {
        Ok(text) => parse(&text).ok_or_else(|| {
            format!(
                "No picture: your list of programs that must never be in one cannot be read, {}: it has the \
                 form of the Mac's. Here it is one program in each line, and nothing else.",
                file.display()
            )
        }),
        Err(why) if why.kind() == ErrorKind::NotFound && !is_lost() => Ok(Vec::new()),
        Err(why) => Err(format!(
            "No picture: your list of programs that must never be in one cannot be read, {}: {why}",
            file.display()
        )),
    }
}

/// One program in each line; what begins with # is a note. None for the list of a Mac, which has other names
/// and more in a line: here it would protect nothing.
fn parse(text: &str) -> Option<Vec<String>> {
    let lines = text.trim_start_matches('\u{FEFF}').lines().map(str::trim);
    let lines = lines.filter(|line| !line.is_empty() && !line.starts_with('#'));
    let ours = |line: &str| {
        let is_other = line.contains('\t') || line.starts_with("never-with ");
        (!is_other).then(|| line.to_owned())
    };
    lines.map(ours).collect()
}

/// Whose window it may be.
#[derive(Debug, PartialEq)]
enum Who<'a> {
    One(&'a str),
    /// It does not say, so it may be anybody's.
    Nameless,
}

fn may_be_one<'a>(window: &Window, list: &'a [String]) -> Option<Who<'a>> {
    if window.names.iter().all(|name| name.trim().is_empty()) {
        return Some(Who::Nameless);
    }
    let is_it = |one: &&String| window.names.iter().any(|name| is_one(name, one));
    list.iter().find(is_it).map(|one| Who::One(one))
}

/// Rather too much than too little. A word catches each name that it is a part of between two dots:
/// `bitwarden` is com.bitwarden.desktop. A whole name catches itself, its helpers, and whoever has the
/// same last word that means something.
fn is_one(name: &str, one: &str) -> bool {
    let (name, one) = (name.trim().to_lowercase(), one.to_lowercase());
    if !one.contains('.') {
        return name.split('.').any(|part| part == one);
    }
    let rest = name.strip_prefix(&one);
    let is_helper = rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));
    is_helper || own(&one).is_some_and(|word| own(&name) == Some(word))
}

/// The last word of a name that is not anybody's.
fn own(name: &str) -> Option<&str> {
    const ANYBODYS: [&str; 6] = ["desktop", "app", "client", "application", "gui", "main"];
    name.rsplit('.').find(|part| !part.is_empty() && !ANYBODYS.contains(part))
}

/// All windows, as the desk says. Hyprland does; no protocol of Wayland says which can be seen.
fn sight() -> Result<Sight, String> {
    let silent = "this desk does not say which programs can be seen";
    let desk = var("HYPRLAND_INSTANCE_SIGNATURE").map_err(|_| silent)?;
    let folder = PathBuf::from(var("XDG_RUNTIME_DIR").map_err(|_| silent)?).join("hypr").join(desk);
    // A desk may run inside another one, and hand on what that one has said about itself.
    if !is_ours(&folder) {
        return Err(silent.into());
    }
    let said = ask(&folder).map_err(|why| format!("Hyprland does not answer ({why})"))?;
    read(&said).ok_or_else(|| "nobody can read what Hyprland says about its windows".into())
}

/// Hyprland writes the number of its process there, and what it is called for WAYLAND_DISPLAY.
fn is_ours(folder: &Path) -> bool {
    let lock = std::fs::read_to_string(folder.join("hyprland.lock")).unwrap_or_default();
    let ours = var("WAYLAND_DISPLAY").unwrap_or_default();
    let ours = Path::new(&ours).file_name().and_then(|name| name.to_str());
    ours.is_some() && lock.lines().nth(1).map(str::trim) == ours
}

fn ask(folder: &Path) -> std::io::Result<String> {
    let mut desk = UnixStream::connect(folder.join(".socket.sock"))?;
    desk.set_read_timeout(Some(TOO_LONG))?;
    desk.set_write_timeout(Some(TOO_LONG))?;
    // All in one answer, so that nothing changes in between.
    desk.write_all(b"[[BATCH]]j/monitors;j/clients;j/animations;j/getoption animations:enabled")?;
    let mut said = String::new();
    desk.read_to_string(&mut said)?;
    Ok(said)
}

/// None for anything about screens and windows that is not exactly as expected.
fn read(said: &str) -> Option<Sight> {
    let mut parts = Deserializer::from_str(said).into_iter::<Value>();
    let (screens, windows) = (parts.next()?.ok()?, parts.next()?.ok()?);
    let moves = parts.next().and_then(Result::ok).zip(parts.next().and_then(Result::ok));
    let settles = moves.and_then(|(moves, on)| settles(&moves, &on)).unwrap_or(TO_BE_SAFE);
    let mut open = Vec::new();
    for screen in screens.as_array()? {
        for which in ["activeWorkspace", "specialWorkspace"] {
            // Without a special one the name is empty.
            open.push(screen.get(which)?.get("name")?.as_str()?);
        }
    }
    // Without a screen there was nothing to take a picture of.
    if open.is_empty() {
        return None;
    }
    let mut there = Vec::new();
    for window in windows.as_array()? {
        let is = |what: &str| window.get(what)?.as_bool();
        let name = |what: &str| Some(window.get(what)?.as_str()?.to_owned());
        let place = window.get("workspace")?.get("name")?.as_str()?;
        // Its own "visible" is no answer: it is true on every workspace. And what is "hidden" as a tab still
        // has its title in the bar over the others.
        let seen = is("pinned")? || place.is_empty() || open.contains(&place);
        let names = [name("class")?, name("initialClass")?];
        if is("mapped")? {
            there.push(Window { names, seen });
        }
    }
    Some(Sight { windows: there, settles })
}

/// How long the longest of those movements lasts in which a window goes away that is still there: with its
/// workspace, or alone to another one, and then it fades. None where that cannot be read, as of a movement
/// with a curve that has no fixed end.
fn settles(moves: &Value, on: &Value) -> Option<Duration> {
    let is_on = on.get("bool").and_then(Value::as_bool);
    if !is_on.or_else(|| Some(on.get("int")?.as_i64()? != 0))? {
        return Some(ONE_MORE);
    }
    let (moves, curves) = (moves.get(0)?.as_array()?, moves.get(1)?.as_array()?);
    let named = |all: &'_ [Value], name: &str| {
        all.iter().find(|one| one.get("name").and_then(Value::as_str) == Some(name)).cloned()
    };
    // Each kind goes as the one behind it, unless somebody has set it.
    let kinds: [&[&str]; 5] = [
        &["workspacesIn", "workspaces", "global"],
        &["workspacesOut", "workspaces", "global"],
        &["specialWorkspaceIn", "specialWorkspace", "workspaces", "global"],
        &["specialWorkspaceOut", "specialWorkspace", "workspaces", "global"],
        &["fadeOut", "fade", "global"],
    ];
    let mut longest = 0.0_f64;
    for kind in kinds {
        let set = |name: &&str| {
            let one = named(moves, name)?;
            one.get("overridden")?.as_bool()?.then_some(one)
        };
        let one = kind.iter().find_map(set)?;
        if one.get("enabled")?.as_bool()? {
            named(curves, one.get("bezier")?.as_str()?)?;
            // It counts in tenths of a second.
            longest = longest.max(one.get("speed")?.as_f64()? / 10.0);
        }
    }
    Some(Duration::try_from_secs_f64(longest).ok()? + ONE_MORE)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As Hyprland 0.57 says it, whose special workspaces have no `id` any more.
    const SCREENS: &str = r#"[{"id": 0, "name": "DP-1", "activeWorkspace": {"address": "2", "id": 2,
        "type": "normal", "name": "2"}, "specialWorkspace": {"address": "", "type": "", "name": ""}},
        {"id": 1, "name": "DP-2", "activeWorkspace": {"address": "5", "id": 5, "type": "normal",
        "name": "5"}, "specialWorkspace": {"address": "special:keys", "type": "special",
        "name": "special:keys"}}]"#;

    fn client(class: &str, place: &str, more: &str) -> String {
        let mapped = !more.contains("unmapped");
        let (hidden, pinned) = (more.contains("hidden"), more.contains("pinned"));
        format!(
            r#"{{"mapped": {mapped}, "hidden": {hidden}, "pinned": {pinned},
            "visible": true, "workspace": {{"name": "{place}"}}, "class": "{class}", "initialClass": "{class}"}}"#
        )
    }

    fn is_seen(class: &str, place: &str, more: &str) -> bool {
        let said = format!("{SCREENS}\n\n\n[{}]", client(class, place, more));
        let sight = read(&said).expect("it is as Hyprland says it");
        sight.windows.first().is_some_and(|window| window.seen)
    }

    #[test]
    fn a_window_is_seen_on_what_a_screen_shows() {
        for place in ["2", "5", "special:keys", ""] {
            assert!(is_seen("a", place, ""), "{place}");
        }
        assert!(!is_seen("a", "3", "") && !is_seen("a", "special:mail", ""), "on others");
        assert!(is_seen("a", "3", "pinned"), "a pinned one is on all of them");
        assert!(is_seen("a", "2", "hidden"), "a tab has its title over the others");
        assert!(!is_seen("a", "2", "unmapped"));
    }

    #[test]
    fn whatever_is_not_as_expected_is_no_answer() {
        let good = client("a", "2", "");
        assert!(read(&format!("{SCREENS}[{good}]")).is_some());
        for said in [
            String::new(),
            "unknown request".into(),
            SCREENS.into(),
            format!("[][{good}]"),
            format!("{SCREENS}[{good}"),
            format!("{SCREENS}{good}"),
            format!("{SCREENS}[{}]", good.replace("pinned", "stuck")),
            format!("{SCREENS}[{}]", good.replace("\"class\"", "\"klass\"")),
            format!("{}[{good}]", SCREENS.replace("specialWorkspace", "other")),
        ] {
            assert_eq!(read(&said), None, "{said}");
        }
    }

    #[test]
    fn a_program_goes_by_its_name_its_whole_name_and_its_helpers() {
        for (name, one) in [
            ("KeePassXC", "keepassxc"),
            ("org.keepassxc.KeePassXC", "KeePassXC"),
            ("KeePassXC", "org.keepassxc.KeePassXC"),
            ("com.example.app.helper", "com.example.app"),
            ("com.bitwarden.desktop", "bitwarden"),
            ("Bitwarden", "com.bitwarden.desktop"),
            ("org.telegram.desktop", "Telegram"),
        ] {
            assert!(is_one(name, one), "{name} is {one}");
        }
        for (name, one) in [
            ("firefox", "KeePassXC"),
            ("com.example.apple", "com.example.app"),
            ("org.telegram.desktop", "com.bitwarden.desktop"),
            ("a.app", "app.desktop"),
        ] {
            assert!(!is_one(name, one), "{name} is not {one}");
        }
    }

    #[test]
    fn a_window_without_a_name_may_be_anybodys() {
        let list = ["KeePassXC".to_owned()];
        let window =
            |now: &str, first: &str| Window { names: [now.into(), first.into()], seen: true };
        assert_eq!(may_be_one(&window("", " "), &list), Some(Who::Nameless));
        assert_eq!(may_be_one(&window("", "KeePassXC"), &list), Some(Who::One("KeePassXC")));
        assert_eq!(may_be_one(&window("", "firefox"), &list), None);
    }

    #[test]
    fn a_window_that_goes_is_waited_for_as_long_as_it_takes() {
        let one = |name: &str, set: bool, on: bool, speed: f64, curve: &str| {
            format!(
                r#"{{"name": "{name}", "overridden": {set}, "bezier": "{curve}", "enabled": {on},
                "speed": {speed}, "style": ""}}"#
            )
        };
        let rest = "workspacesIn workspacesOut specialWorkspaceIn specialWorkspaceOut specialWorkspace \
                    fadeOut fade";
        let rest: Vec<_> = rest.split(' ').map(|name| one(name, false, false, 0.0, "")).collect();
        let wait = |global: String, spaces: String, on: &str| {
            let moves = format!(r#"[[{global},{spaces},{}],[{{"name": "ease"}}]]"#, rest.join(","));
            let said = format!("{SCREENS}[]{moves}{{\"option\": \"animations:enabled\", {on}}}");
            read(&said).expect("it is as Hyprland says it").settles
        };
        let (on, off) = (r#""bool": true"#, r#""bool": false"#);
        let global = |speed| one("global", true, true, speed, "ease");
        let spaces = |set, is_on, speed| one("workspaces", set, is_on, speed, "ease");
        let after = |millis| Duration::from_millis(millis) + ONE_MORE;
        assert_eq!(wait(global(3.0), spaces(true, true, 6.0), on), after(600));
        assert_eq!(
            wait(global(3.0), spaces(false, true, 0.0), on),
            after(300),
            "as the one behind it"
        );
        assert_eq!(wait(global(3.0), spaces(true, false, 9.0), on), after(300), "that one is off");
        assert_eq!(wait(global(3.0), spaces(true, true, 6.0), off), ONE_MORE);
        assert_eq!(
            wait(global(3.0), spaces(true, true, 6.0), r#""int": 0"#),
            ONE_MORE,
            "an older one"
        );
        for global in
            [one("global", true, true, 3.0, "spring"), one("global", false, true, 8.0, "ease")]
        {
            assert_eq!(wait(global, spaces(false, true, 0.0), on), TO_BE_SAFE, "nobody knows");
        }
        assert_eq!(wait(global(3.0), spaces(true, true, 6.0), "?"), TO_BE_SAFE, "not to be read");
    }

    #[test]
    fn a_link_that_leads_nowhere_is_a_list_that_is_lost() {
        let home = std::env::temp_dir().join(format!("nark-never-{}", std::process::id()));
        std::fs::create_dir(&home).expect("a folder of its own");
        let link = |name: &str| {
            std::os::unix::fs::symlink("/nowhere/at/all", home.join(name)).expect("a link");
        };
        link("file.txt");
        link("folder");
        let there = home.join("there.txt");
        std::fs::write(&there, "KeePassXC").expect("a file");
        let lists = ["none.txt", "none/none.txt", "file.txt", "folder/none.txt", "there.txt"]
            .map(|name| list_in(&home.join(name)));
        std::fs::remove_dir_all(&home).expect("it is ours");
        let [none, no_folder, file, folder, there] = lists;
        assert_eq!((none, no_folder), (Ok(Vec::new()), Ok(Vec::new())));
        assert!(file.is_err() && folder.is_err());
        assert_eq!(there, Ok(vec!["KeePassXC".to_owned()]));
    }

    #[test]
    fn the_list_is_one_program_in_each_line() {
        let text = "\u{FEFF}# keys\r\nKeePassXC\r\n\r\n  1Password \n#x";
        assert_eq!(parse(text), Some(vec!["KeePassXC".to_owned(), "1Password".to_owned()]));
        assert_eq!(parse(""), Some(Vec::new()));
        for of_a_mac in ["never-with 1\ncom.example.keys", "KeePassXC\ncom.example.keys\tKeys"] {
            assert_eq!(parse(of_a_mac), None);
        }
    }
}
