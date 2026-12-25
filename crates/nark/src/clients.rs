//! The programs that must never be in a picture. The owner picks them from what runs; the list
//! stays on this Mac. Window titles are never read, only which program a window belongs to.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};
use objc2_core_foundation::{CFRetained, CFString};
use objc2_core_graphics::{
    CGWindowListCopyWindowInfo, CGWindowListOption, kCGNullWindowID, kCGWindowAlpha,
    kCGWindowBounds, kCGWindowLayer, kCGWindowOwnerName, kCGWindowOwnerPID,
};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;

const FIRST_LINE: &str = "never-with 1";
/// Icons in the menu bar are windows too, but show nothing of the program's content. A panel that
/// opens from one can lie on the same level, so the height decides.
const MENU_BAR_LEVEL: i64 = 25;
const MENU_BAR_HEIGHT: f64 = 44.0;
/// Some programs keep an empty window of a pixel or two on the screen.
const SPECK: f64 = 2.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub id: String,
    pub name: String,
}

pub enum Sight {
    Clear,
    Seen(String),
    Unreadable,
}

pub fn home() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    Some(home.join("Library/Application Support/Nark"))
}

fn write(name: &str, text: &str) -> io::Result<()> {
    put(name, text, true)
}

/// `safe` waits until it is on the disk.
fn put(name: &str, text: &str, safe: bool) -> io::Result<()> {
    let folder = home().ok_or(io::ErrorKind::NotFound)?;
    fs::DirBuilder::new().recursive(true).mode(0o700).create(&folder)?;
    let (new, file) = (folder.join(format!("{name}.new")), folder.join(name));
    let mut options = fs::OpenOptions::new();
    let mut out = options.write(true).create(true).truncate(true).mode(0o600).open(&new)?;
    out.write_all(text.as_bytes())?;
    if safe {
        out.sync_all()?;
    }
    fs::rename(new, file)
}

/// Nothing is on the list until the owner puts it there. None if there is a list that cannot be
/// understood: then nobody knows what must not be seen.
pub fn load() -> Option<Vec<Program>> {
    chosen(fs::read_to_string(home()?.join("never-with.txt")))
}

fn chosen(file: io::Result<String>) -> Option<Vec<Program>> {
    match file {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Some(Vec::new()),
        file => parse(&file.ok()?),
    }
}

fn parse(text: &str) -> Option<Vec<Program>> {
    let mut lines = text.lines();
    if lines.next()? != FIRST_LINE {
        return None;
    }
    let program = |line: &str| {
        let (id, name) = line.split_once('\t')?;
        (!name.is_empty()).then(|| Program { id: id.into(), name: name.into() })
    };
    let mut list: Vec<_> = lines.map(program).collect();
    // The last line says the file is whole.
    match list.pop() {
        Some(Some(end)) if end.id == "end" && end.name == list.len().to_string() => {
            list.into_iter().collect()
        }
        _ => None,
    }
}

pub fn save(list: &[Program]) -> io::Result<()> {
    write("never-with.txt", &text(list))
}

fn text(list: &[Program]) -> String {
    let mut text = format!("{FIRST_LINE}\n");
    for program in list {
        text += &format!("{}\t{}\n", program.id, program.name);
    }
    text + &format!("end\t{}\n", list.len())
}

/// Whether the layer is up or a letter is on its way, with the number of this process. It comes
/// between the key and the picture, so it does not wait for the disk, which can take a tenth of a
/// second. If the power fails, this process is gone as well.
pub fn note_state(busy: bool) -> io::Result<()> {
    let text = format!("{} {}\n", std::process::id(), if busy { "busy" } else { "idle" });
    put("state", &text, false)
}

/// macOS was asked for the permission. If a later start still has none, the switch that macOS shows
/// may belong to a build from before.
pub fn note_asked() {
    // Without it the window only says a little less.
    let _ = write("asked", "");
}

pub fn has_asked() -> bool {
    home().is_some_and(|home| home.join("asked").exists())
}

/// For the first start that has the permission: true if macOS was asked for it, and that is over now.
pub fn forget_asked() -> bool {
    home().is_some_and(|home| fs::remove_file(home.join("asked")).is_ok())
}

/// scripts/install.sh keeps the version before in here, so there was one.
pub fn had_another() -> bool {
    home().is_some_and(|home| home.join("version-before").exists())
}

/// How often a picture was finished: this number is all that is kept about use.
pub fn count() -> u64 {
    let read = |home: PathBuf| fs::read_to_string(home.join("count.txt")).ok();
    home().and_then(read).and_then(|text| text.trim().parse().ok()).unwrap_or(0)
}

pub fn count_one() {
    // A lost count is no reason to bother anybody.
    let _ = write("count.txt", &format!("{}\n", count() + 1));
}

fn describe(app: &NSRunningApplication) -> Program {
    let plain = |s: Option<Retained<NSString>>| {
        s.map(|s| s.to_string().replace(['\t', '\n', '\r'], " ")).unwrap_or_default()
    };
    let (id, name) = (plain(app.bundleIdentifier()), plain(app.localizedName()));
    let name = if name.is_empty() { id.clone() } else { name };
    Program { id, name }
}

/// Whether a person put this program on the Mac: it is none of macOS's own, and no part of another.
fn was_installed(path: &str) -> bool {
    let of_macos = ["/System/", "/Library/", "/usr/"].iter().any(|place| path.starts_with(place));
    let apps = path.split('/').filter(|part| part.ends_with(".app"));
    !of_macos && apps.count() == 1
}

/// The programs that run now and may show something, by name, without this one: those with an icon
/// in the Dock, and those that live in the menu bar, as some password managers do.
pub fn running() -> Vec<Program> {
    let me = std::process::id() as i32;
    let mut list = Vec::new();
    for app in NSWorkspace::sharedWorkspace().runningApplications() {
        let program = describe(&app);
        let path = || app.bundleURL().and_then(|url| url.path()).map(|path| path.to_string());
        let is_shown = match app.activationPolicy() {
            NSApplicationActivationPolicy::Regular => true,
            NSApplicationActivationPolicy::Accessory => path().is_some_and(|p| was_installed(&p)),
            _ => false,
        };
        if is_shown
            && app.processIdentifier() != me
            && !program.name.is_empty()
            && !list.contains(&program)
        {
            list.push(program);
        }
    }
    list.sort_by_key(|program| program.name.to_lowercase());
    list
}

fn is_one_of(window: &Program, never: &[Program]) -> Option<String> {
    let same = |p: &&Program| {
        let id = !p.id.is_empty()
            && window.id.strip_prefix(&p.id).is_some_and(|rest| {
                // A helper of the program: com.example.app.helper.
                rest.is_empty() || rest.starts_with('.')
            });
        id || p.name.to_lowercase() == window.name.to_lowercase()
    };
    never.iter().find(same).map(|p| p.name.clone())
}

thread_local! {
    static OWNERS: RefCell<HashMap<i64, Option<Program>>> = RefCell::default();
}

/// Forget who the processes are and ask again, while nobody is waiting: a number can be given to
/// another process later.
pub fn warm(never: &[Program]) {
    OWNERS.take();
    look(never);
}

/// Whether a window of one of these programs is on any screen now, even behind another window.
pub fn look(never: &[Program]) -> Sight {
    if never.is_empty() {
        return Sight::Clear;
    }
    let options = CGWindowListOption::OptionOnScreenOnly;
    let Some(list) = CGWindowListCopyWindowInfo(options, kCGNullWindowID) else {
        return Sight::Unreadable;
    };
    // SAFETY: a CFArray of CFDictionary with CFString keys is an NSArray of NSDictionary.
    let list: Retained<NSArray<NSDictionary<NSString, AnyObject>>> =
        unsafe { Retained::from_raw(CFRetained::into_raw(list).as_ptr().cast()) }
            .expect("not null");
    if list.is_empty() {
        return Sight::Unreadable;
    }
    for window in &list {
        // SAFETY: constant strings of the system.
        let (alpha, layer, pid, name) = unsafe {
            (
                number(&window, kCGWindowAlpha),
                number(&window, kCGWindowLayer),
                number(&window, kCGWindowOwnerPID),
                value(&window, kCGWindowOwnerName),
            )
        };
        let (width, height) = size(&window);
        let within = |side: Option<f64>, most: f64| side.is_some_and(|side| side <= most);
        let on_menu_bar = layer.is_some_and(|layer| layer.as_i64() == MENU_BAR_LEVEL);
        // What cannot be read counts as visible.
        if alpha.is_some_and(|alpha| alpha.as_f64() <= 0.0)
            || within(width, SPECK)
            || within(height, SPECK)
            || (on_menu_bar && within(height, MENU_BAR_HEIGHT))
        {
            continue;
        }
        let Some(pid) = pid.map(|pid| pid.as_i64()) else {
            return Sight::Unreadable;
        };
        // Asking macOS about a process is the slow part, so what it said is kept. The name of the
        // window's owner is read anew every time and counts beside it.
        let owner = OWNERS.with_borrow_mut(|owners| {
            let ask = || {
                let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32);
                app.map(|app| describe(&app))
            };
            owners.entry(pid).or_insert_with(ask).clone()
        });
        let name = name
            .and_then(|name| name.downcast::<NSString>().ok())
            .map(|name| name.to_string())
            .filter(|name| !name.is_empty());
        if owner.is_none() && name.is_none() {
            return Sight::Unreadable;
        }
        let by_name = name.map(|name| Program { id: String::new(), name });
        for program in owner.iter().chain(&by_name) {
            if let Some(name) = is_one_of(program, never) {
                return Sight::Seen(name);
            }
        }
    }
    Sight::Clear
}

fn value(
    window: &NSDictionary<NSString, AnyObject>,
    key: &CFString,
) -> Option<Retained<AnyObject>> {
    // SAFETY: a CFString is an NSString.
    window.objectForKey(unsafe { &*(&raw const *key).cast::<NSString>() })
}

fn number(
    window: &NSDictionary<NSString, AnyObject>,
    key: &CFString,
) -> Option<Retained<NSNumber>> {
    value(window, key)?.downcast().ok()
}

fn size(window: &NSDictionary<NSString, AnyObject>) -> (Option<f64>, Option<f64>) {
    // SAFETY: a constant string of the system.
    let bounds = unsafe { value(window, kCGWindowBounds) };
    let bounds = bounds.and_then(|bounds| bounds.downcast::<NSDictionary>().ok());
    let side = |key: &str| {
        let side = bounds.as_ref()?.objectForKey(&NSString::from_str(key))?;
        Some(side.downcast::<NSNumber>().ok()?.as_f64())
    };
    (side("Width"), side("Height"))
}

/// What the self-test asks of this file: nothing of the screen or the disk is read.
pub fn check() -> Result<(), String> {
    let program = |id: &str, name: &str| Program { id: id.into(), name: name.into() };
    let list = vec![program("com.example.one", "One"), program("", "Two")];
    if parse(&text(&list)).as_ref() != Some(&list) || parse(&text(&[])) != Some(Vec::new()) {
        return Err("the list of programs does not come back as it was saved".into());
    }
    let cut = text(&list).replace("end\t2\n", "");
    if parse(&cut).is_some() || parse("").is_some() {
        return Err("half a list of programs is taken for a whole one".into());
    }
    if chosen(Err(io::ErrorKind::NotFound.into())) != Some(Vec::new()) {
        return Err("without a list not every program is let through".into());
    }
    if chosen(Ok(cut)).is_some() || chosen(Err(io::ErrorKind::PermissionDenied.into())).is_some() {
        return Err("a list that cannot be read is taken for an empty one".into());
    }
    let hit = |id, name| is_one_of(&program(id, name), &list).is_some();
    if !hit("com.example.one", "x") || !hit("com.example.one.helper", "x") || !hit("", "two") {
        return Err("a ticked program is not recognised".into());
    }
    if hit("com.example.onemore", "x") || hit("", "") {
        return Err("a program that is not ticked is taken for a ticked one".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_a_person_installed_is_offered_from_the_menu_bar() {
        for path in ["/Applications/Vault.app", "/Users/you/Applications/Sub/Vault.app"] {
            assert!(was_installed(path), "{path}");
        }
        for path in [
            "/System/Library/CoreServices/ControlCenter.app",
            "/System/Applications/Mail.app",
            "/Library/Input Methods/Letters.app",
            "/Applications/Browser.app/Contents/Frameworks/Browser Helper.app",
            "/opt/tools/bin/agent",
        ] {
            assert!(!was_installed(path), "{path}");
        }
    }
}
