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
use objc2_foundation::{NSArray, NSBundle, NSDictionary, NSNumber, NSString, NSURL};
use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::ffi::c_void;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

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
    /// A window of this one, and nobody can say what it belongs to.
    Unknown(String),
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

/// All programs that `path` lies in or is, from the outermost. A folder may only be called like one.
fn programs_on(path: &str) -> impl Iterator<Item = &str> {
    let ends = path.match_indices('/').map(|(end, _)| end).chain([path.len()]);
    let is_program = |start: &&str| {
        let says = Path::new(start).join("Contents/Info.plist");
        start.to_lowercase().ends_with(".app") && says.try_exists().unwrap_or(true)
    };
    ends.map(|end| &path[..end]).filter(is_program)
}

/// None where it does not say who it is.
fn program_at(app: &str) -> Option<Program> {
    let id = NSBundle::bundleWithPath(&NSString::from_str(app))?.bundleIdentifier()?.to_string();
    let name = Path::new(app).file_stem()?.to_string_lossy().into_owned();
    Some(Program { id, name })
}

/// All that a process may be known as: what it is `itself`, at `own`, and the programs that its file
/// lies in at `path`. A helper may have an id and a name that say nothing of the other. None where
/// nobody says where it lies, or in what: then it may be one that must not be seen.
fn whose(itself: Option<Program>, own: Option<&str>, path: Option<&str>) -> Option<Vec<Program>> {
    let around = programs_on(path?).filter(|app| own != Some(*app)).map(program_at);
    itself.into_iter().map(Some).chain(around).collect()
}

/// Where a process lies: its `file`, as the kernel knows it, also after a move. It knows none that was
/// built anew meanwhile. Then what is `said` of it counts, but only where something is: it can be a
/// mere name, or a place from before.
fn place(file: Option<String>, said: [Option<&str>; 2]) -> Option<String> {
    file.or_else(|| said.into_iter().flatten().find_map(there))
}

fn there(path: &str) -> Option<String> {
    Some(fs::canonicalize(path).ok()?.to_string_lossy().into_owned())
}

unsafe extern "C" {
    // libproc.h
    fn proc_pidpath(pid: i32, buffer: *mut c_void, size: u32) -> i32;
}

fn file_of(pid: i32) -> Option<String> {
    // The most it takes, PROC_PIDPATHINFO_MAXSIZE.
    let mut path = [0_u8; 4096];
    // SAFETY: it writes no more than the size it is told.
    let long = unsafe { proc_pidpath(pid, path.as_mut_ptr().cast(), path.len() as u32) };
    let path = path.get(..usize::try_from(long).ok()?)?;
    (!path.is_empty()).then(|| String::from_utf8_lossy(path).into_owned())
}

fn owner(pid: i32) -> Option<Vec<Program>> {
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid);
    let app = app.as_deref();
    let path = |url: Option<Retained<NSURL>>| Some(url?.path()?.to_string());
    let own = path(app.and_then(NSRunningApplication::bundleURL));
    let file = path(app.and_then(NSRunningApplication::executableURL));
    let place = place(file_of(pid), [own.as_deref(), file.as_deref()]);
    whose(app.map(describe), own.as_deref().and_then(there).as_deref(), place.as_deref())
}

thread_local! {
    static OWNERS: RefCell<HashMap<i64, Vec<Program>>> = RefCell::default();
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
        // What nobody could say is asked again at the next look.
        let owner = OWNERS.with_borrow_mut(|owners| match owners.entry(pid) {
            Entry::Occupied(known) => Some(known.get().clone()),
            Entry::Vacant(new) => Some(new.insert(owner(pid as i32)?).clone()),
        });
        let name = name
            .and_then(|name| name.downcast::<NSString>().ok())
            .map(|name| name.to_string())
            .filter(|name| !name.is_empty());
        let by_name = name.map(|name| Program { id: String::new(), name });
        for program in owner.iter().flatten().chain(&by_name) {
            if let Some(name) = is_one_of(program, never) {
                return Sight::Seen(name);
            }
        }
        if owner.is_none() {
            return by_name.map_or(Sight::Unreadable, |unknown| Sight::Unknown(unknown.name));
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

    /// Built like 1Password 8, whose helper is called `2BUA8C4S2C.com.1password.browser-helper`.
    #[test]
    fn a_helper_is_the_program_it_lies_in() {
        let folder = std::env::temp_dir().join(format!("nark-helper-{}", std::process::id()));
        let (vault, bare) = (folder.join("Vault.app"), folder.join("Bare.app"));
        fs::create_dir_all(vault.join("Contents")).unwrap();
        fs::create_dir_all(bare.join("Contents")).unwrap();
        fs::write(bare.join("Contents/Info.plist"), "no property list").unwrap();
        let says = "<plist version=\"1.0\"><dict><key>CFBundleIdentifier</key>\
                    <string>com.example.vault</string></dict></plist>";
        fs::write(vault.join("Contents/Info.plist"), says).unwrap();

        let program = |id: &str, name: &str| Program { id: id.into(), name: name.into() };
        let never = [program("com.example.vault", "Vault 8")];
        let small = || Some(program("TEAM.com.example.vault-helper", "Small Window"));
        let at = |app: &Path, inside: &str| format!("{}/Contents/{inside}", app.display());
        let is_seen = |all: Option<Vec<Program>>| {
            all.map(|all| all.iter().any(|program| is_one_of(program, &never).is_some()))
        };
        let (app, file) = ("Library/LoginItems/Small.app", "Library/LoginItems/Small.app/small");
        let own = at(&vault, app);
        assert_eq!(is_seen(whose(small(), Some(&own), Some(&at(&vault, file)))), Some(true));
        let tool = at(&vault, "MacOS/tool");
        assert_eq!(is_seen(whose(None, None, Some(&tool))), Some(true), "it is no app");
        // The one that is listed may lie in another itself, or in a folder that is only called so.
        let outer = folder.join("Outer.app/Contents/MacOS");
        fs::create_dir_all(&outer).unwrap();
        fs::rename(&vault, outer.join("Vault.app")).unwrap();
        let deep = at(&outer.join("Vault.app"), file);
        assert_eq!(is_seen(whose(small(), Some(&own), Some(&deep))), Some(true), "and was moved");
        // Whatever cannot be known may be one of them.
        assert_eq!(whose(small(), Some(&own), None), None, "nobody says where it lies");
        assert_eq!(whose(small(), None, Some(&at(&bare, file))), None, "nor in what");
        // All others are not.
        let other = || Some(program("com.example.other", "Other"));
        // One without an id of its own is known by its name.
        let itself = bare.to_str();
        assert_eq!(
            whose(other(), itself, Some(&at(&bare, "MacOS/other"))),
            Some(vec![other().unwrap()])
        );
        let built = Some("/tmp/shop.app/built/other");
        assert_eq!(whose(other(), None, built), Some(vec![other().unwrap()]));
        let macos = "/System/Library/CoreServices/WindowServer";
        assert_eq!(is_seen(whose(None, None, Some(macos))), Some(false));
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn it_is_known_where_this_process_lies() {
        let me = std::env::current_exe().unwrap().canonicalize().unwrap();
        assert_eq!(file_of(std::process::id() as i32).as_deref(), me.to_str());
        assert_eq!(file_of(-1), None);
        // The kernel's word comes first; a place that is said counts only where something is.
        let (me, gone) = (me.to_str(), Some("/Applications/No such Vault.app"));
        let kernel = || Some("/Vault.app/Contents/helper".to_owned());
        assert_eq!(place(kernel(), [me, me]), kernel());
        assert_eq!(place(None, [gone, Some("com.example.service")]), None);
        assert_eq!(place(None, [gone, me]).as_deref(), me, "built anew at the same place");
    }
}
