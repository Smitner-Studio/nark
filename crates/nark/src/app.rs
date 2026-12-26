//! Nark in the menu bar: the key, the permission, the check for programs that must not be seen,
//! and everything the flow wants done that is not on the layer itself.

use crate::capture::{self, Image};
use crate::clients::{self, Program, Sight};
use crate::finish::{self, Finished};
use crate::hotkey::{self, Key};
use crate::layer::{self, Layer};
use crate::look::{self, Face, color, font};
use crate::outside::{Mac, Outside, Work};
use crate::practice::{self, Practice};
use crate::teller::Teller;
use crate::{guard, log};
use agents::{Answer, Letter, Person, Target};
use dispatch2::{DispatchQueue, DispatchTime};
use flow::{Do, Flow, Forget, Input, KEPT_FOR, State, Store, Take};
use marks::{Frame, Origin, Rect};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameDarkAqua, NSApplication,
    NSApplicationActivationPolicy, NSApplicationDelegate, NSBackingStoreType, NSButton,
    NSControlSize, NSControlStateValueOff, NSControlStateValueOn, NSEvent, NSEventMask,
    NSEventModifierFlags, NSLayoutAttribute, NSMenu, NSMenuDelegate, NSMenuItem, NSPopover,
    NSPopoverBehavior, NSRunningApplication, NSScreen, NSStackView, NSStatusBar, NSStatusItem,
    NSTextField, NSTextInputContextKeyboardSelectionDidChangeNotification,
    NSUserInterfaceLayoutOrientation, NSVariableStatusItemLength, NSView, NSViewController,
    NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask, NSWorkspace,
    NSWorkspaceApplicationKey, NSWorkspaceDidActivateApplicationNotification,
    NSWorkspaceScreensDidSleepNotification, NSWorkspaceSessionDidResignActiveNotification,
    NSWorkspaceWillSleepNotification,
};
use objc2_core_graphics::{CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess};
use objc2_foundation::{
    NSArray, NSBundle, NSDate, NSDistributedNotificationCenter, NSEdgeInsets,
    NSISO8601DateFormatOptions, NSISO8601DateFormatter, NSNotification, NSNotificationCenter,
    NSNotificationSuspensionBehavior, NSPoint, NSRect, NSRectEdge, NSSize, NSString, NSTimeZone,
    NSURL,
};
use serde_json::Value;
use std::cell::{Cell, OnceCell, Ref, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

const WIDE: f64 = 460.0;
/// The keys are named on the layer until the owner has finished so many pictures.
const LEARNING: u64 = 3;
/// How long a notice at the menu bar stands.
const NOTICE: Duration = Duration::from_secs(4);
/// And one that says that nobody was told, which must not be missed.
const NOT_TOLD: Duration = Duration::from_secs(20);
/// The list of agents is asked for again while the layer is up.
const ASK_AGAIN: Duration = Duration::from_secs(30);
/// So long macOS may take for a picture. Until then the layer lies over the screen and holds nothing.
const TOO_LONG: Duration = Duration::from_secs(10);
/// So many letters of a reason fit into the menu.
const MENU_WIDE: usize = 60;
/// The first moments after the key belong to the layer and the picture.
const AFTER_KEY: Duration = Duration::from_millis(400);
/// Takes the permission of an earlier build away, so that macOS asks for this one.
const FORGET: &str = "tccutil reset ScreenCapture studio.smitner.nark";

/// What a notice at the menu bar offers to do.
#[derive(Clone, Copy)]
pub enum More {
    /// To open this page.
    Page(&'static str),
    /// To tell somebody else the same.
    Another,
}

/// What the small window tells; the self-test makes its own.
struct Facts {
    allowed: bool,
    chosen: Vec<Program>,
    running: Vec<Program>,
    /// There was another version on this Mac before.
    had_another: bool,
}

pub struct Ivars {
    outside: Box<dyn Outside>,
    flow: RefCell<Flow>,
    /// One for each screen, made beforehand.
    layers: RefCell<Vec<Rc<Layer>>>,
    /// The one that is shown now, or was last.
    up: RefCell<Option<Rc<Layer>>>,
    image: RefCell<Option<Image>>,
    /// The one that has come and waits for the second look, by its number in the flow.
    caught: RefCell<Option<(u64, Image)>>,
    /// Those that can be opened again, the same way.
    kept: RefCell<Vec<(u64, Image)>>,
    /// When the key went down, and how long the look at what is open took, in milliseconds.
    began: Cell<Option<Instant>>,
    looked: Cell<u64>,
    /// The picture that is being made ready for a letter.
    finished: RefCell<Option<Receiver<Option<Finished>>>>,
    teller: OnceCell<Teller>,
    /// Hears the presses in other programs, while the layer is up.
    presses: RefCell<Option<Retained<AnyObject>>>,
    /// What the file about it says.
    said_busy: Cell<Option<bool>>,
    never: RefCell<Option<Vec<Program>>>,
    /// Empty where Nark only copies.
    targets: Arc<[Target]>,
    /// The lists that do not answer, by the place of their target, and why.
    silent: RefCell<BTreeMap<usize, String>>,
    store: Option<Store>,
    item: OnceCell<Retained<NSStatusItem>>,
    notice: RefCell<Option<Retained<NSPopover>>>,
    /// What the button in that one opens.
    page: Cell<Option<&'static str>>,
    /// The line about the last letter in the menu that is open, or was last.
    letter: RefCell<Option<Retained<NSMenuItem>>>,
    window: RefCell<Option<Retained<NSWindow>>>,
    has_key: Cell<bool>,
    allowed: Cell<bool>,
    asked: Cell<bool>,
    /// An earlier start of the app has asked macOS already.
    asked_before: Cell<bool>,
    practice: RefCell<Practice>,
    /// The made-up page while the small window shows it.
    made_up: RefCell<Option<Retained<NSView>>>,
    note: RefCell<String>,
    choosing: Cell<bool>,
    ticked: RefCell<Vec<Program>>,
    /// The programs of the boxes, by the tag of the box.
    offered: RefCell<Vec<Program>>,
}

/// Adds an entry to the menu: its title, what it does, its key, and whether it can be chosen.
type Add<'a> = dyn Fn(&str, Option<Sel>, &str, bool) -> Retained<NSMenuItem> + 'a;

/// The number of the picture that is open or was last, for whoever asks from another thread.
static OPEN: AtomicU64 = AtomicU64::new(0);
/// The picture of the letter that is asked for by itself now, or 0.
static ASKED_FOR: AtomicU64 = AtomicU64::new(0);

define_class!(
    // SAFETY: NSObject asks nothing of a subclass, and `App` has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct App;

    unsafe impl NSObjectProtocol for App {}

    unsafe impl NSApplicationDelegate for App {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _notification: &NSNotification) {
            self.start();
        }

        #[unsafe(method(applicationDidBecomeActive:))]
        fn did_become_active(&self, _notification: &NSNotification) {
            // The permission may have been given in the meantime.
            self.fill();
        }

        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn should_handle_reopen(&self, _app: &NSApplication, _visible: bool) -> bool {
            self.show_window();
            false
        }

        #[unsafe(method(applicationDidChangeScreenParameters:))]
        fn did_change_screens(&self, _notification: &NSNotification) {
            self.feed(Input::LostKeyboard);
            self.make_layers();
            if self.allowed() {
                capture::warm();
            }
        }
    }

    unsafe impl NSMenuDelegate for App {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: &NSMenu) {
            self.fill_menu(menu);
        }
    }

    impl App {
        #[unsafe(method(take:))]
        fn take(&self, _sender: Option<&AnyObject>) {
            self.key(0.0);
        }

        #[unsafe(method(openLast:))]
        fn open_last(&self, _sender: Option<&AnyObject>) {
            self.reopen();
        }

        #[unsafe(method(neverWith:))]
        fn never_with(&self, _sender: Option<&AnyObject>) {
            self.choose();
            self.show_window();
        }

        #[unsafe(method(openSettings:))]
        fn open_settings(&self, _sender: Option<&AnyObject>) {
            const LIST: &str =
                "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture";
            if let Err(e) = std::process::Command::new("/usr/bin/open").arg(LIST).spawn() {
                self.note(&format!("System Settings did not open: {e}"));
                self.fill();
            }
        }

        #[unsafe(method(tellAnother:))]
        fn tell_another(&self, _sender: Option<&AnyObject>) {
            if let Some(notice) = self.ivars().notice.take() {
                notice.close();
            }
            let screens = self.screens();
            self.feed(Input::TellAnother(screens));
        }

        #[unsafe(method(openPage:))]
        fn open_page(&self, _sender: Option<&AnyObject>) {
            let page = self.ivars().page.get();
            if let Some(url) = page.and_then(|page| NSURL::URLWithString(&NSString::from_str(page))) {
                NSWorkspace::sharedWorkspace().openURL(&url);
            }
        }

        #[unsafe(method(again:))]
        fn again(&self, sender: Option<&AnyObject>) {
            if let Err(e) = open_again() {
                self.note(&format!("Quit Nark and open it yourself, please: {e}."));
                return self.fill();
            }
            NSApplication::sharedApplication(self.mtm()).terminate(sender);
        }

        #[unsafe(method(psst:))]
        fn psst(&self, _sender: Option<&AnyObject>) {
            let quiet = !is_quiet();
            if let Err(e) = set_quiet(quiet) {
                return self.say(&format!("That could not be kept: {e}"));
            }
            if let Some(teller) = self.ivars().teller.get() {
                teller.set_quiet(quiet);
            }
        }

        #[unsafe(method(practise:))]
        fn practise(&self, _sender: Option<&AnyObject>) {
            *self.ivars().practice.borrow_mut() = Practice::Page;
            self.ivars().choosing.set(false);
            self.show_window();
        }

        #[unsafe(method(openWindow:))]
        fn open_window(&self, _sender: Option<&AnyObject>) {
            self.ivars().practice.take();
            self.show_window();
        }

        #[unsafe(method(askMacOS:))]
        fn ask_macos(&self, _sender: Option<&AnyObject>) {
            self.ivars().practice.take();
            self.ivars().asked.set(true);
            clients::note_asked();
            CGRequestScreenCaptureAccess();
            self.fill();
        }

        #[unsafe(method(tick:))]
        fn tick(&self, sender: &NSButton) {
            let ivars = self.ivars();
            let offered = ivars.offered.borrow();
            let Some(program) = offered.get(sender.tag() as usize) else { return };
            let mut ticked = ivars.ticked.borrow_mut();
            ticked.retain(|p| p != program);
            if sender.state() == NSControlStateValueOn {
                ticked.push(program.clone());
            }
        }

        #[unsafe(method(saveList:))]
        fn save_list(&self, _sender: Option<&AnyObject>) {
            let ivars = self.ivars();
            match clients::save(&ivars.ticked.borrow()) {
                Ok(()) => {
                    ivars.choosing.set(false);
                    *ivars.never.borrow_mut() = clients::load();
                    self.note("");
                    // What has come onto the list may be on any of them.
                    self.feed(Input::Forget(Forget::All));
                }
                Err(e) => self.note(&format!("The list could not be saved: {e}")),
            }
            self.fill();
        }

        #[unsafe(method(changeList:))]
        fn change_list(&self, _sender: Option<&AnyObject>) {
            self.choose();
            self.fill();
        }

        #[unsafe(method(keyboardChanged:))]
        fn keyboard_changed(&self, _notification: &NSNotification) {
            self.ivars().has_key.set(hotkey::register(on_key));
            self.fill();
        }

        #[unsafe(method(programCame:))]
        fn program_came(&self, notification: &NSNotification) {
            // SAFETY: a constant string of the system.
            let key = unsafe { NSWorkspaceApplicationKey };
            let program = notification.userInfo().and_then(|info| info.objectForKey(key));
            let program = program.and_then(|p| p.downcast::<NSRunningApplication>().ok());
            if program.is_some_and(|p| p.processIdentifier() != std::process::id() as i32) {
                self.feed(Input::LostKeyboard);
            }
        }

        #[unsafe(method(ownerWent:))]
        fn owner_went(&self, _notification: &NSNotification) {
            // First out of what is open: only then it is one that they were in the middle of.
            self.feed(Input::LostKeyboard);
            self.feed(Input::Forget(Forget::Finished));
        }
    }
);

thread_local! {
    /// AppKit does not hold its delegate.
    static APP: RefCell<Option<Retained<App>>> = const { RefCell::new(None) };
}

fn app() -> Option<Retained<App>> {
    APP.with_borrow(Clone::clone)
}

type Later = Box<dyn FnOnce(&App) + Send>;

/// What was put off, where no run loop brings it: in the self-test.
static PUT_OFF: Mutex<Option<VecDeque<Later>>> = Mutex::new(None);

/// Do something with the app on the main thread, after what runs there now.
pub fn later(work: impl FnOnce(&App) + Send + 'static) {
    if let Ok(mut put_off) = PUT_OFF.lock()
        && let Some(put_off) = &mut *put_off
    {
        return put_off.push_back(Box::new(work));
    }
    DispatchQueue::main().exec_async(move || {
        if let Some(app) = app() {
            work(&app);
        }
    });
}

/// Lets go of a picture once it has been kept long enough: by the clock on the wall, which runs on
/// while the Mac sleeps.
fn keep_for_a_while(picture: u64) {
    let then = DispatchTime::WALLTIME_NOW.time(KEPT_FOR.as_nanos() as i64);
    let forget = move || {
        if let Some(app) = app() {
            app.feed(Input::Forget(Forget::One(picture)));
        }
    };
    DispatchQueue::main().after(then, forget).expect("ten minutes from now is a time");
}

/// What the mouse and the keyboard do on a layer.
fn on_layer(input: Input) {
    if let Some(app) = app() {
        app.feed(input);
    }
}

fn on_key(key: Key, ago: f64) {
    if let Some(app) = app() {
        match key {
            Key::Take => app.key(ago),
            Key::Escape => app.feed(Input::Escape),
        }
    }
}

/// Ask once whether the letter about this picture was opened, and tell the flow. One question at a
/// time, whoever asks.
fn ask_for(target: &Target, picture: u64, letter: &str) -> Option<bool> {
    static ASKING: Mutex<()> = Mutex::new(());
    let _alone = ASKING.lock();
    let opened = agents::opened(target, letter);
    later(move |app| {
        app.feed(Input::Opened { picture, opened, at: clock() });
        let line = app.ivars().flow.borrow().last_letter();
        if let (Some(item), Some(line)) = (&*app.ivars().letter.borrow(), line) {
            item.setTitle(&NSString::from_str(&line));
        }
    });
    opened
}

/// The hour and the minute, as the owner's clock says it.
fn clock() -> String {
    time_now().get(11..16).unwrap_or_default().to_owned()
}

/// This moment as ISO 8601, with the offset of the owner's clock.
fn time_now() -> String {
    NSISO8601DateFormatter::stringFromDate_timeZone_formatOptions(
        &NSDate::now(),
        &NSTimeZone::localTimeZone(),
        NSISO8601DateFormatOptions::WithInternetDateTime,
    )
    .to_string()
}

/// Which Nark this is, and the commit it was built from, as scripts/bundle.sh wrote it down.
pub fn version() -> String {
    let written = |key: &str| {
        let value = NSBundle::mainBundle().objectForInfoDictionaryKey(&NSString::from_str(key))?;
        value.downcast::<NSString>().ok().map(|value| value.to_string())
    };
    let version = written("CFBundleShortVersionString");
    let commit = written("BuiltFromCommit").unwrap_or_else(|| "not bundled".into());
    format!("Nark {} ({commit})", version.as_deref().unwrap_or(env!("CARGO_PKG_VERSION")))
}

/// Something of macOS waits until this Nark is gone, and opens it then.
fn open_again() -> std::io::Result<()> {
    const WAIT: &str = "n=0; while kill -0 \"$1\" 2> /dev/null && [ $n -lt 100 ]; do \
                        sleep 0.1; n=$((n + 1)); done; exec /usr/bin/open \"$2\"";
    let me = std::process::id().to_string();
    let app = NSBundle::mainBundle().bundlePath().to_string();
    std::process::Command::new("/bin/sh").args(["-c", WAIT, "nark", &me, &app]).spawn()?;
    Ok(())
}

/// The psst is on until the owner switches it off: then there is this file.
fn quiet_file() -> Option<PathBuf> {
    Some(clients::home()?.join("quiet"))
}

fn is_quiet() -> bool {
    quiet_file().is_some_and(|file| file.exists())
}

fn set_quiet(quiet: bool) -> std::io::Result<()> {
    let file = quiet_file().ok_or(std::io::ErrorKind::NotFound)?;
    if quiet { std::fs::write(file, "") } else { std::fs::remove_file(file) }
}

/// macOS puts apps nobody looks at to sleep, and the key would then find a drowsy one. The Mac
/// itself may still go to sleep.
pub fn stay_awake() {
    const WHILE_THE_MAC_IS_AWAKE: u64 = 0x00FF_FFFF & !(1 << 20);
    const AT_ONCE: u64 = 0xFF_0000_0000;
    let why = NSString::from_str("Nark answers its key at once");
    // SAFETY: the selectors and their types are as NSProcessInfo's header has them.
    let held: Retained<AnyObject> = unsafe {
        let process: Retained<AnyObject> = msg_send![class!(NSProcessInfo), processInfo];
        msg_send![
            &process,
            beginActivityWithOptions: WHILE_THE_MAC_IS_AWAKE | AT_ONCE,
            reason: &*why,
        ]
    };
    // It holds as long as this object lives, which is as long as the app.
    std::mem::forget(held);
}

fn millis(since: Instant) -> u64 {
    since.elapsed().as_millis() as u64
}

pub fn run(main: MainThreadMarker) {
    let ns_app = NSApplication::sharedApplication(main);
    ns_app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let (targets, wrong) = match targets() {
        Ok(targets) => (targets, None),
        Err(why) => {
            (Vec::new(), Some(format!("No agent can be told: agents.json is not in order, {why}.")))
        }
    };
    let this = App::new(targets, Box::new(Mac), main);
    if let Some(wrong) = wrong {
        this.note(&wrong);
    }
    ns_app.setDelegate(Some(ProtocolObject::from_ref(&*this)));
    ns_app.setMainMenu(Some(&main_menu(main)));
    APP.set(Some(this));
    ns_app.run();
}

/// Who can be told from here, as the owner's file says. Without one Nark only copies.
fn targets() -> Result<Vec<Target>, String> {
    let Some(home) = clients::home() else { return Ok(Vec::new()) };
    let text = match std::fs::read_to_string(home.join("agents.json")) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.to_string()),
    };
    agents::read(&text)
}

/// Where this lies on the screens. None while it is in no window.
fn place_of(view: &NSView) -> Option<NSRect> {
    let window = view.window()?;
    Some(window.convertRectToScreen(view.convertRect_toView(view.bounds(), None)))
}

/// A state of the small window, for the self-test.
#[derive(Default)]
pub struct Shown {
    pub practice: Practice,
    /// Another program has the key.
    pub no_key: bool,
    pub allowed: bool,
    pub asked: bool,
    pub asked_before: bool,
    pub choosing: bool,
}

/// For the self-test: the small window with made-up programs and off the screen.
pub fn small_window(shown: Shown, main: MainThreadMarker) -> Retained<NSWindow> {
    let this = App::new(Vec::new(), Box::new(Mac), main);
    let window = this.new_window();
    *this.ivars().window.borrow_mut() = Some(window.clone());
    this.ivars().has_key.set(!shown.no_key);
    *this.ivars().practice.borrow_mut() = shown.practice;
    this.ivars().asked.set(shown.asked);
    this.ivars().asked_before.set(shown.asked_before);
    this.ivars().choosing.set(shown.choosing);
    let names = ["Calendar", "Client portal", "Ledger", "Mail", "Notes with a rather long name"];
    let running: Vec<_> =
        names.iter().map(|name| Program { id: String::new(), name: (*name).into() }).collect();
    this.ivars().ticked.borrow_mut().push(running[1].clone());
    let chosen = Vec::new();
    this.write_from(Facts { allowed: shown.allowed, chosen, running, had_another: false });
    window
}

/// For the self-test and the film: the app itself, with this one layer in the place of the screens.
/// It has no menu and no key, and what it puts off waits for [`App::catch_up`].
pub fn stand_in(
    targets: Vec<Target>,
    layer: Layer,
    outside: Box<dyn Outside>,
    main: MainThreadMarker,
) -> Retained<App> {
    if let Ok(mut put_off) = PUT_OFF.lock() {
        *put_off = Some(VecDeque::new());
    }
    let this = App::new(targets, outside, main);
    this.ivars().layers.borrow_mut().push(Rc::new(layer));
    layer::set_hearer(on_layer);
    APP.set(Some(this.clone()));
    this
}

/// For the self-test: the notice at the menu bar, in a window that is never shown.
pub fn notice_window(
    words: &str,
    more: Option<More>,
    main: MainThreadMarker,
) -> Retained<NSWindow> {
    let this = App::new(Vec::new(), Box::new(Mac), main);
    let window = this.new_window();
    let notice = this.notice(words, more);
    window.setContentView(Some(&notice));
    window.setContentSize(notice.fittingSize());
    window
}

/// Without a menu macOS gives the small window no shortcuts.
fn main_menu(main: MainThreadMarker) -> Retained<NSMenu> {
    let bar = NSMenu::new(main);
    let entries = [
        ("Close", sel!(performClose:), "w"),
        ("Hide Nark", sel!(hide:), "h"),
        ("Quit Nark", sel!(terminate:), "q"),
    ];
    let menu = NSMenu::new(main);
    for (title, action, key) in entries {
        menu.addItem(&entry(title, Some(action), key, None, main));
    }
    let holder = NSMenuItem::new(main);
    holder.setSubmenu(Some(&menu));
    bar.addItem(&holder);
    bar
}

fn entry(
    title: &str,
    action: Option<Sel>,
    key: &str,
    target: Option<&AnyObject>,
    main: MainThreadMarker,
) -> Retained<NSMenuItem> {
    // SAFETY: each action exists on its target and takes the sender; `APP` keeps the app alive.
    unsafe {
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(main),
            &NSString::from_str(title),
            action,
            &NSString::from_str(key),
        );
        item.setTarget(target);
        item
    }
}

impl App {
    fn new(
        targets: Vec<Target>,
        outside: Box<dyn Outside>,
        main: MainThreadMarker,
    ) -> Retained<App> {
        let store = clients::home().map(Store::new);
        let memory = store.as_ref().map(|store| store.memory(&targets)).unwrap_or_default();
        let first = targets.iter().find_map(|target| Some((target.place, target.first.clone()?)));
        let this = App::alloc(main).set_ivars(Ivars {
            outside,
            flow: RefCell::new(Flow::new(!targets.is_empty(), first, memory)),
            layers: RefCell::default(),
            up: RefCell::default(),
            image: RefCell::default(),
            caught: RefCell::default(),
            kept: RefCell::default(),
            began: Cell::default(),
            looked: Cell::default(),
            finished: RefCell::default(),
            teller: OnceCell::new(),
            presses: RefCell::default(),
            said_busy: Cell::default(),
            never: RefCell::default(),
            targets: targets.into(),
            silent: RefCell::default(),
            store,
            item: OnceCell::new(),
            notice: RefCell::default(),
            page: Cell::default(),
            letter: RefCell::default(),
            window: RefCell::default(),
            has_key: Cell::default(),
            allowed: Cell::default(),
            asked: Cell::default(),
            asked_before: Cell::new(clients::has_asked()),
            practice: RefCell::default(),
            made_up: RefCell::default(),
            note: RefCell::default(),
            choosing: Cell::default(),
            ticked: RefCell::default(),
            offered: RefCell::default(),
        });
        // SAFETY: NSObject's own initialiser.
        unsafe { msg_send![super(this), init] }
    }

    fn start(&self) {
        let ivars = self.ivars();
        layer::set_hearer(on_layer);
        self.menu_bar();
        *ivars.never.borrow_mut() = clients::load();
        ivars.has_key.set(hotkey::register(on_key));
        self.watch();
        self.make_layers();
        stay_awake();
        time_now();
        let allowed = self.allowed();
        if allowed {
            capture::warm();
        }
        clients::warm(ivars.never.borrow().as_deref().unwrap_or_default());
        if let Some(store) = ivars.store.clone() {
            std::thread::spawn(move || {
                loop {
                    if let Err(e) = store.clean(SystemTime::now()) {
                        eprintln!("nark: old pictures stay behind: {e}");
                    }
                    std::thread::sleep(Duration::from_secs(6 * 3600));
                }
            });
        }
        self.ask_people(Duration::ZERO);
        let has_none = clients::count() == 0;
        if has_none && !allowed && !ivars.asked_before.get() {
            *ivars.practice.borrow_mut() = Practice::Page;
        }
        if ivars.never.borrow().is_none() {
            self.note("Your list of programs cannot be read. Please choose them anew.");
            self.choose();
            self.show_window();
        } else if !allowed || clients::forget_asked() || has_none || !ivars.note.borrow().is_empty()
        {
            self.show_window();
        }
    }

    fn watch(&self) {
        // SAFETY: each action takes the notification, and the app lives to the end.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                self,
                sel!(keyboardChanged:),
                Some(NSTextInputContextKeyboardSelectionDidChangeNotification),
                None,
            );
            let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
            for (action, what) in [
                (sel!(programCame:), NSWorkspaceDidActivateApplicationNotification),
                (sel!(ownerWent:), NSWorkspaceWillSleepNotification),
                (sel!(ownerWent:), NSWorkspaceScreensDidSleepNotification),
                (sel!(ownerWent:), NSWorkspaceSessionDidResignActiveNotification),
            ] {
                workspace.addObserver_selector_name_object(self, action, Some(what), None);
            }
            // It is in no header, and the only word there is of a locked screen. At once: else it
            // would wait until Nark is the program in front, and Nark hardly ever is.
            NSDistributedNotificationCenter::defaultCenter()
                .addObserver_selector_name_object_suspensionBehavior(
                    self,
                    sel!(ownerWent:),
                    Some(&NSString::from_str("com.apple.screenIsLocked")),
                    None,
                    NSNotificationSuspensionBehavior::DeliverImmediately,
                );
        }
    }

    /// A press on another screen goes to another program: the layer has no business staying. On its
    /// own screen it can only be on something above the layer, such as a program for dictation. At
    /// rest nobody listens to what other programs get.
    fn hear_presses(&self, up: bool) {
        let mut heard = self.ivars().presses.borrow_mut();
        if heard.is_some() == up {
            return;
        }
        if let Some(monitor) = heard.take() {
            // SAFETY: this is what macOS gave for it, and it is given back once.
            unsafe { NSEvent::removeMonitor(&monitor) };
            return;
        }
        let block = block2::RcBlock::new(|_event: std::ptr::NonNull<NSEvent>| {
            later(|app| {
                let at = NSEvent::mouseLocation();
                if !app.ivars().up.borrow().as_ref().is_some_and(|layer| layer.holds(at)) {
                    app.feed(Input::LostKeyboard);
                }
            });
        });
        let presses = NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown;
        *heard = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(presses, &block);
    }

    fn make_layers(&self) {
        let main = self.mtm();
        let layers: Vec<_> =
            NSScreen::screens(main).iter().map(|s| Rc::new(Layer::over(&s, main))).collect();
        layers.iter().for_each(|layer| layer.warm());
        *self.ivars().layers.borrow_mut() = layers;
    }

    /// The key went down `ago` seconds ago.
    fn key(&self, ago: f64) {
        let began = Instant::now().checked_sub(Duration::from_secs_f64(ago.clamp(0.0, 5.0)));
        let began = began.unwrap_or_else(Instant::now);
        if let Some(page) = self.page() {
            return self.practise_on(&page);
        }
        if self.ivars().never.borrow().is_none() {
            self.choose();
            return self.show_window();
        }
        if !self.allowed() {
            return self.show_window();
        }
        let mouse = NSEvent::mouseLocation();
        let Some(layer) = self.layer_at(mouse) else {
            return self.say("No picture: macOS does not say where the pointer is.");
        };
        let program = NSWorkspace::sharedWorkspace().frontmostApplication();
        let take = Take {
            screen: layer.display,
            frame: layer.frame,
            only: None,
            bar: layer.bar,
            program: program
                .and_then(|p| p.localizedName())
                .map(|name| seen::seen_in_a_line(&name.to_string())),
            taken_at: time_now(),
        };
        self.ivars().began.set(Some(began));
        self.feed(Input::Key(take));
    }

    /// Has the picture taken of the screen where the layer comes up, and says when it is there.
    fn catch(&self, number: u64, layer: &Layer) {
        let began = self.ivars().began.get().unwrap_or_else(Instant::now);
        self.ivars().outside.take(
            layer,
            Box::new(move |image| {
                let there = millis(began);
                later(move |app| {
                    let got = image.map(|image| {
                        *app.ivars().caught.borrow_mut() = Some((number, image));
                    });
                    app.feed(Input::Picture { number, got });
                    let (looked, laid) = (app.ivars().looked.get(), millis(began));
                    log::line(&format!("check {looked} ms, picture {there} ms, shown {laid} ms"));
                });
            }),
        );
        // Where the picture has come, this one is nobody's.
        let none = move || {
            if let Some(app) = app() {
                app.feed(Input::Picture { number, got: Err("macOS did not answer".into()) });
            }
        };
        let then = DispatchTime::NOW.time(TOO_LONG.as_nanos() as i64);
        DispatchQueue::main().after(then, none).expect("ten seconds from now is a time");
    }

    /// From now on it is about this screen.
    fn go_to(&self, screen: u32) -> Option<Rc<Layer>> {
        let ivars = self.ivars();
        let layer = ivars.layers.borrow().iter().find(|layer| layer.display == screen).cloned();
        *ivars.up.borrow_mut() = layer.clone();
        layer
    }

    /// The made-up page, if that is what the key is meant for. Where the real screen may be seen,
    /// somebody with another program in front means that one.
    fn page(&self) -> Option<Retained<NSView>> {
        let page = self.ivars().made_up.borrow().clone()?;
        let window = page.window()?;
        let is_there = window.isVisible() && window.isOnActiveSpace();
        (is_there && (window.isKeyWindow() || !self.allowed())).then_some(page)
    }

    /// The real layer with nothing but the made-up page on it: beside the page one sees through to
    /// the screen as it is.
    fn practise_on(&self, page: &NSView) {
        let Some(place) = place_of(page) else { return };
        let (x, y) = (place.origin.x, place.origin.y);
        let middle = NSPoint::new(x + place.size.width / 2.0, y + place.size.height / 2.0);
        let Some(layer) = self.layer_at(middle) else { return };
        let (screen, frame, place) = (layer.display, layer.frame, layer.found(place));
        // The window may hang over the end of the screen.
        let (right, bottom) = (place.x + place.width, place.y + place.height);
        let (left, top) = (place.x.max(0.0), place.y.max(0.0));
        let only = Rect {
            x: left,
            y: top,
            width: (right.min(frame.width()) - left).max(0.0),
            height: (bottom.min(frame.height()) - top).max(0.0),
        };
        let taken_at = time_now();
        let take = Take { screen, frame, only: Some(only), bar: 0.0, program: None, taken_at };
        self.feed(Input::Key(take));
    }

    /// The made-up page in place of the screen: macOS is asked for no picture.
    fn catch_page(&self, number: u64, layer: &Layer) {
        let page = self.ivars().made_up.borrow().clone();
        let image = page.and_then(|page| {
            practice::on_screen(&page, layer.found(place_of(&page)?), layer.frame)
        });
        later(move |app| {
            let got = image.map(|image| *app.ivars().caught.borrow_mut() = Some((number, image)));
            let got = got.ok_or_else(|| "the made-up page cannot be drawn".into());
            app.feed(Input::Picture { number, got });
        });
    }

    /// Once given, the permission holds as long as the app runs, and asking macOS takes time.
    fn allowed(&self) -> bool {
        let allowed = &self.ivars().allowed;
        allowed.set(allowed.get() || CGPreflightScreenCaptureAccess());
        allowed.get()
    }

    fn layer_at(&self, at: NSPoint) -> Option<Rc<Layer>> {
        let layers = self.ivars().layers.borrow();
        layers.iter().find(|layer| layer.holds(at)).or(layers.first()).cloned()
    }

    /// Beside the owner's hand: until the edges are there, a frame simply follows it.
    fn find_edges(&self) {
        let ivars = self.ivars();
        let frame = ivars.up.borrow().as_ref().map(|layer| layer.frame);
        let (Some(frame), Some(image)) = (frame, ivars.image.borrow().clone()) else { return };
        let picture = ivars.flow.borrow().picture();
        self.beside(move || {
            if let Some(edges) = finish::edges(&image, frame) {
                later(move |app| app.feed(Input::Edges { picture, edges }));
            }
        });
    }

    fn reopen(&self) {
        let ivars = self.ivars();
        if *ivars.flow.borrow().state() != State::Waiting {
            return;
        }
        self.feed(Input::OpenLast(self.screens()));
    }

    fn screens(&self) -> Vec<(u32, Frame)> {
        self.ivars().layers.borrow().iter().map(|l| (l.display, l.frame)).collect()
    }

    /// Holds no picture that the flow does not keep.
    fn let_go(&self) {
        let ivars = self.ivars();
        let flow = ivars.flow.borrow();
        ivars.kept.borrow_mut().retain(|kept| flow.keeps(kept.0));
        ivars.caught.take();
    }

    fn beside(&self, work: impl FnOnce() + Send + 'static) {
        let work: Work = Box::new(work);
        self.ivars().outside.beside(work);
    }

    pub fn feed(&self, input: Input) {
        if let Some(layer) = &*self.ivars().up.borrow() {
            layer.stop_for(&input);
        }
        let to_do = match self.ivars().flow.try_borrow_mut() {
            Ok(mut flow) => flow.on(input),
            // AppKit said this while it was doing something for the flow: right after that, then.
            Err(_) => return later(move |app| app.feed(input)),
        };
        // The picture sets off before the layer is gone, so that there is no gap between them.
        if to_do.iter().any(|act| matches!(act, Do::Send { .. }))
            && let (Some(teller), Some(layer)) =
                (self.ivars().teller.get(), &*self.ivars().up.borrow())
        {
            let (picture, from) = layer.part();
            teller.tell(picture, from);
        }
        // First out of the way, then the work.
        if to_do.iter().any(|act| matches!(act, Do::Leave { .. })) {
            self.ivars().outside.down(self.ivars().up.borrow().as_deref());
            self.sign(false);
        }
        for act in to_do {
            self.act(act);
        }
        self.tell_state();
        let asked_for = {
            let flow = self.ivars().flow.borrow();
            OPEN.store(flow.picture(), SeqCst);
            flow.waits_for().unwrap_or(0)
        };
        ASKED_FOR.store(asked_for, SeqCst);
        let up = *self.ivars().flow.borrow().state() != State::Waiting;
        self.hear_presses(up);
    }

    fn tell_state(&self) {
        let ivars = self.ivars();
        let busy = {
            let flow = ivars.flow.borrow();
            *flow.state() != State::Waiting || flow.is_sending()
        };
        if ivars.said_busy.replace(Some(busy)) != Some(busy) {
            ivars.outside.state(busy);
        }
    }

    fn act(&self, act: Do) {
        let ivars = self.ivars();
        let up = ivars.up.borrow().clone();
        match act {
            Do::Look => {
                let began = Instant::now();
                let never = ivars.never.borrow().clone().unwrap_or_default();
                let forbids = why_not(&never);
                ivars.looked.set(millis(began));
                self.feed(Input::Looked(forbids));
            }
            Do::Catch(number) => {
                let (screen, only) = {
                    let flow = ivars.flow.borrow();
                    (flow.take().screen, flow.take().only)
                };
                match self.go_to(screen) {
                    Some(layer) if only.is_some() => self.catch_page(number, &layer),
                    Some(layer) => self.catch(number, &layer),
                    None => {
                        let got = Err("its screen has gone".into());
                        self.feed(Input::Picture { number, got });
                    }
                }
            }
            Do::Hold(number) => {
                let caught = ivars.caught.take().filter(|caught| caught.0 == number);
                if let (Some(layer), Some((_, image))) = (up, caught) {
                    layer.picture(Some(&image));
                    *ivars.image.borrow_mut() = Some(image);
                    self.find_edges();
                }
            }
            Do::AskWho => self.ask_people(AFTER_KEY),
            Do::Show => {
                if let Some(layer) = up {
                    let learning = clients::count() < LEARNING;
                    layer.clear(!ivars.outside.leaves_us_out(), learning);
                    self.raise(&layer);
                }
            }
            Do::ShowLast(picture) => {
                let screen = ivars.flow.borrow().take().screen;
                let mut kept = ivars.kept.borrow_mut();
                let at = kept.iter().position(|kept| kept.0 == picture);
                if let (Some(layer), Some(at)) = (self.go_to(screen), at) {
                    let (_, image) = kept.remove(at);
                    layer.clear(false, false);
                    layer.picture(Some(&image));
                    *ivars.image.borrow_mut() = Some(image);
                    self.raise(&layer);
                    self.find_edges();
                }
            }
            Do::Finish { crop, marks } => {
                let Some(frame) = up.map(|layer| layer.frame) else { return };
                let Some(image) = ivars.image.borrow().clone() else { return };
                let (picture, when, program, practised) = {
                    let flow = ivars.flow.borrow();
                    let (taken, picture) = (flow.take(), flow.picture());
                    let when = flow::when(&taken.taken_at);
                    (picture, when, taken.program.clone(), taken.only.is_some())
                };
                ivars.outside.clipboard(None);
                let (ready, finished) = channel();
                *ivars.finished.borrow_mut() = Some(finished);
                self.beside(move || {
                    let origin = Origin { when: when.as_deref(), program: program.as_deref() };
                    let done = finish::render(&image, frame, &marks, crop, &origin);
                    let marked = done.as_ref().map(|done| done.marked.clone());
                    // Nobody listens if there is no letter.
                    let _ = ready.send(done);
                    later(move |app| {
                        let copy = |png: &[u8]| app.ivars().outside.clipboard(Some(png));
                        let done = marked.as_deref().is_some_and(copy);
                        app.feed(Input::Copied { picture, done });
                        if let Some(marked) = marked.filter(|_| practised) {
                            *app.ivars().practice.borrow_mut() = Practice::Made(marked);
                            app.show_window();
                        }
                    });
                    clients::count_one();
                });
            }
            Do::Send { picture, to, text, data } => self.send(picture, to, text, data),
            Do::Told(words) => self.say(&words),
            Do::NotTold(why, page) => {
                if let Some(teller) = ivars.teller.get() {
                    teller.refuse();
                }
                self.say_for(&why, page.map(More::Page), NOT_TOLD);
            }
            Do::AskFor { picture, target, letter } => {
                self.ask_now_and_then(picture, target, letter)
            }
            Do::NotRead(words, another) => {
                self.say_for(&words, another.then_some(More::Another), NOT_TOLD);
            }
            Do::Leave { kept } => {
                // If there is a letter, it has taken this by now.
                ivars.finished.take();
                let image = ivars.image.take();
                if let (Some(picture), Some(image)) = (kept, image) {
                    ivars.kept.borrow_mut().push((picture, image));
                    keep_for_a_while(picture);
                }
                self.let_go();
                if let Some(layer) = up {
                    layer.clear(true, false);
                }
                ivars.outside.warm(self);
            }
            Do::LetGo => self.let_go(),
            Do::Say(words) => self.say(&words),
            Do::Redraw
            | Do::Landed(_)
            | Do::Edit { .. }
            | Do::CloseEdit
            | Do::Find
            | Do::CloseFind => {
                if let Some(layer) = up {
                    layer.act(&act, &ivars.flow.borrow().view());
                }
            }
        }
    }

    fn raise(&self, layer: &Layer) {
        self.ivars().outside.up(layer);
        self.sign(true);
    }

    /// What macOS lists may have changed. Without the permission it would ask for that now.
    pub fn warm(&self) {
        if self.allowed() {
            capture::warm();
        }
        later(|app| clients::warm(app.ivars().never.borrow().as_deref().unwrap_or_default()));
    }

    /// The sign in the menu bar is orange as long as the layer is there.
    fn sign(&self, open: bool) {
        let button = self.ivars().item.get().and_then(|item| item.button(self.mtm()));
        if let Some(button) = button {
            button.setContentTintColor(open.then(|| color(look::ACCENT)).as_deref());
        }
    }

    fn send(&self, picture: u64, to: Person, text: String, data: Value) {
        let ivars = self.ivars();
        let finished = ivars.finished.take();
        let (targets, store) = (ivars.targets.clone(), ivars.store.clone());
        self.beside(move || {
            let sent = || {
                let (target, store) = (targets.get(to.target)?, store?);
                let Some(finished) = finished.and_then(|ready| ready.recv().ok().flatten()) else {
                    return Some(Answer::Refused("the picture could not be made".into()));
                };
                let marked = target.wants(flow::MARKED).then_some(&finished.marked[..]);
                Some(match store.keep(&finished.raw_png(), &data, marked) {
                    Ok(attachments) => agents::send(target, &to, &Letter { text, attachments }),
                    Err(e) => Answer::Refused(format!("the files: {e}")),
                })
            };
            let nobody = || Answer::Refused("nobody can be reached from here".into());
            // Where it breaks off, nobody knows how far it came.
            let sent = finish::unbroken(sent);
            let answer = sent.map_or(Answer::Unsure, |sent| sent.unwrap_or_else(nobody));
            later(move |app| {
                app.feed(Input::Sent { picture, answer, at: clock() });
                let Ivars { store, flow, targets, .. } = app.ivars();
                if let Some(store) = store
                    && let Err(e) = store.save(flow.borrow().memory(), targets)
                {
                    eprintln!("nark: who was sent to last is not kept: {e}");
                }
            });
        });
    }

    /// Whether the last letter was opened, until it was, or nobody wants to know any more.
    fn ask_now_and_then(&self, picture: u64, target: usize, letter: String) {
        let targets = self.ivars().targets.clone();
        self.beside(move || {
            let told = Instant::now();
            while let Some(wait) = flow::next_look(told.elapsed()) {
                std::thread::sleep(wait);
                if ASKED_FOR.load(SeqCst) != picture
                    || ask_for(&targets[target], picture, &letter) == Some(true)
                {
                    return;
                }
            }
            later(move |app| app.feed(Input::AskedEnough(picture)));
        });
    }

    /// Ask who is there, now and as long as the layer stands. Nobody waits for the answer.
    fn ask_people(&self, first_wait: Duration) {
        let picture = self.ivars().flow.borrow().picture();
        // Each on its own: a list that is slow or away holds up nobody else.
        for target in 0..self.ivars().targets.len() {
            let targets = self.ivars().targets.clone();
            self.beside(move || {
                std::thread::sleep(first_wait);
                // Whoever left at once has told nobody, and nobody hears that the key was pressed.
                if !first_wait.is_zero() && !guard::is_up() {
                    return;
                }
                loop {
                    let answer = agents::ask(&targets[target]);
                    later(move |app| {
                        let silent = &app.ivars().silent;
                        match answer {
                            Ok(people) => {
                                silent.borrow_mut().remove(&target);
                                app.feed(Input::People { target, people });
                            }
                            Err(why) => {
                                silent.borrow_mut().insert(target, why);
                            }
                        }
                    });
                    std::thread::sleep(ASK_AGAIN);
                    if picture != OPEN.load(SeqCst) || !guard::is_up() {
                        break;
                    }
                }
            });
        }
    }

    fn menu_bar(&self) {
        let main = self.mtm();
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        if let Some(button) = item.button(main) {
            button.setToolTip(Some(&NSString::from_str(&format!("Nark: {}", hotkey::NAME))));
        }
        let menu = NSMenu::new(main);
        menu.setAutoenablesItems(false);
        menu.setDelegate(Some(ProtocolObject::from_ref(self)));
        item.setMenu(Some(&menu));
        if let Some(button) = item.button(main) {
            let teller = Teller::new(button, main);
            teller.set_quiet(is_quiet());
            let _ = self.ivars().teller.set(teller);
        }
        self.tell_state();
        let _ = self.ivars().item.set(item);
    }

    fn fill_menu(&self, menu: &NSMenu) {
        let main = self.mtm();
        menu.removeAllItems();
        let add = |title: &str, action: Option<Sel>, key: &str, open: bool| {
            let item = entry(title, action, key, Some(self), main);
            item.setEnabled(open);
            menu.addItem(&item);
            item
        };
        let take = add("Take a Picture", Some(sel!(take:)), "y", true);
        take.setKeyEquivalentModifierMask(
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift,
        );
        let last = self.ivars().flow.borrow().last().is_some();
        add("Open the Last One", Some(sel!(openLast:)), "", last);
        self.add_letter(&add);
        for why in self.ivars().silent.borrow().values() {
            let why: String = why.chars().take(MENU_WIDE).collect();
            add(&format!("No List of Agents: {why}"), None, "", false);
        }
        menu.addItem(&NSMenuItem::separatorItem(main));
        add("Never with These Programs…", Some(sel!(neverWith:)), "", true);
        add("Try It on a Made-up Page", Some(sel!(practise:)), "", true);
        let psst = add("Say Psst", Some(sel!(psst:)), "", true);
        psst.setState(if is_quiet() { NSControlStateValueOff } else { NSControlStateValueOn });
        if !CGPreflightScreenCaptureAccess() {
            add("macOS Has to Allow It…", Some(sel!(openWindow:)), "", true);
        }
        menu.addItem(&NSMenuItem::separatorItem(main));
        add(&version(), None, "", false).setAttributedTitle(Some(&look::hint(&version(), 11.0)));
        menu.addItem(&entry("Quit Nark", Some(sel!(terminate:)), "q", None, main));
    }

    /// What is known of the last letter. It is asked for once more, so that it is known now.
    fn add_letter(&self, add: &Add) {
        let ivars = self.ivars();
        let flow = ivars.flow.borrow();
        *ivars.letter.borrow_mut() = flow.last_letter().map(|line| add(&line, None, "", false));
        if flow.can_tell_another() {
            add("Tell Somebody Else…", Some(sel!(tellAnother:)), "", true);
        }
        if let Some((picture, target, letter)) = flow.asks_for() {
            let (targets, letter) = (ivars.targets.clone(), letter.to_owned());
            self.beside(move || {
                ask_for(&targets[target], picture, &letter);
            });
        }
    }

    /// One line at the menu bar icon, for a few seconds. It takes no keyboard.
    fn say(&self, words: &str) {
        self.say_for(words, None, NOTICE);
    }

    fn say_for(&self, words: &str, more: Option<More>, how_long: Duration) {
        self.ivars().outside.say(self, words, more, how_long);
    }

    pub fn hang_out(&self, words: &str, more: Option<More>, how_long: Duration) {
        let main = self.mtm();
        let ivars = self.ivars();
        if let Some(before) = ivars.notice.take() {
            before.close();
        }
        let Some(button) = ivars.item.get().and_then(|item| item.button(main)) else { return };
        let stack = self.notice(words, more);
        let holder = NSViewController::new(main);
        holder.setView(&stack);
        let popover = NSPopover::new(main);
        popover.setBehavior(NSPopoverBehavior::ApplicationDefined);
        popover.setAnimates(false);
        // SAFETY: a constant string of the system.
        let dark = unsafe { NSAppearanceNameDarkAqua };
        popover.setAppearance(NSAppearance::appearanceNamed(dark).as_deref());
        popover.setContentViewController(Some(&holder));
        popover.setContentSize(stack.fittingSize());
        popover.showRelativeToRect_ofView_preferredEdge(button.bounds(), &button, NSRectEdge::MinY);
        *ivars.notice.borrow_mut() = Some(popover);
        static LATEST: AtomicU64 = AtomicU64::new(0);
        let this = LATEST.fetch_add(1, SeqCst) + 1;
        std::thread::spawn(move || {
            std::thread::sleep(how_long);
            later(move |app| {
                if LATEST.load(SeqCst) == this
                    && let Some(notice) = app.ivars().notice.take()
                {
                    notice.close();
                }
            });
        });
    }

    /// What a notice at the menu bar holds.
    fn notice(&self, words: &str, more: Option<More>) -> Retained<NSStackView> {
        let main = self.mtm();
        let label = label(words, 14.0, Face::Plain, look::HEAD, 300.0, main);
        let more = more.map(|more| match more {
            More::Page(page) => {
                self.ivars().page.set(Some(page));
                self.button("What to do", sel!(openPage:))
            }
            More::Another => self.button("Tell somebody else", sel!(tellAnother:)),
        });
        let more = more.iter().map(|button| &**button as &NSView);
        let views: Vec<_> = [&*label as &NSView].into_iter().chain(more).collect();
        let below = NSStackView::stackViewWithViews(&NSArray::from_slice(&views), main);
        below.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        below.setAlignment(NSLayoutAttribute::Leading);
        below.setSpacing(10.0);
        // A stack that sets its views to the left leaves no margin at the right.
        let stack = beside(&[&below], main);
        stack.setEdgeInsets(NSEdgeInsets { top: 10.0, left: 14.0, bottom: 10.0, right: 14.0 });
        stack
    }

    /// For the self-test: do what was put off, as the main thread would do it next.
    pub fn catch_up(&self) {
        let next = || PUT_OFF.lock().ok()?.as_mut()?.pop_front();
        while let Some(work) = next() {
            work(self);
        }
    }

    /// For the self-test, as the next five are.
    pub fn flow(&self) -> Ref<'_, Flow> {
        self.ivars().flow.borrow()
    }

    pub fn begin_with(&self, flow: Flow) {
        *self.ivars().flow.borrow_mut() = flow;
    }

    pub fn first_layer(&self) -> Option<Rc<Layer>> {
        self.ivars().layers.borrow().first().cloned()
    }

    /// The key, as if it were pressed while the small window shows the made-up page, which nobody
    /// sees. Where the page lies on the screen of the first layer.
    pub fn practise_unseen(&self) -> Option<Rect> {
        let (ivars, window) = (self.ivars(), self.new_window());
        *ivars.practice.borrow_mut() = Practice::Page;
        *ivars.window.borrow_mut() = Some(window.clone());
        let (chosen, running) = (Vec::new(), Vec::new());
        self.write_from(Facts { allowed: false, chosen, running, had_another: false });
        let all = self.first_layer()?.window().frame();
        let (left, top) = (all.origin.x + 500.0, all.origin.y + all.size.height - 200.0);
        window.setFrameTopLeftPoint(NSPoint::new(left, top));
        let page = ivars.made_up.borrow().clone()?;
        self.practise_on(&page);
        ivars.flow.borrow().take().only
    }

    pub fn practice(&self) -> Practice {
        self.ivars().practice.borrow().clone()
    }

    pub fn hears_presses(&self) -> bool {
        self.ivars().presses.borrow().is_some()
    }

    fn note(&self, text: &str) {
        *self.ivars().note.borrow_mut() = text.to_owned();
    }

    /// Show the boxes, with what is saved already ticked.
    fn choose(&self) {
        let ivars = self.ivars();
        if !ivars.choosing.replace(true) {
            *ivars.ticked.borrow_mut() = clients::load().unwrap_or_default();
        }
    }

    fn show_window(&self) {
        self.ivars().outside.show(self);
    }

    pub fn bring_up(&self) {
        let there = self.ivars().window.borrow().clone();
        let window = there.unwrap_or_else(|| {
            let window = self.new_window();
            *self.ivars().window.borrow_mut() = Some(window.clone());
            self.write();
            window.center();
            window
        });
        self.fill();
        #[allow(deprecated)] // `activate` alone asks politely, and macOS may say no.
        NSApplication::sharedApplication(self.mtm()).activateIgnoringOtherApps(true);
        window.makeKeyAndOrderFront(None);
    }

    fn new_window(&self) -> Retained<NSWindow> {
        let main = self.mtm();
        // SAFETY: held by a `Retained`, so closing must not let go of it once more.
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(main),
                NSRect::new(NSPoint::ZERO, NSSize::new(WIDE + 48.0, 300.0)),
                NSWindowStyleMask::Titled | NSWindowStyleMask::Closable,
                NSBackingStoreType::Buffered,
                true,
            );
            window.setReleasedWhenClosed(false);
            window
        };
        window.setTitle(&NSString::from_str("Nark"));
        window.setCollectionBehavior(NSWindowCollectionBehavior::MoveToActiveSpace);
        // SAFETY: a constant string of the system.
        let dark = unsafe { NSAppearanceNameDarkAqua };
        window.setAppearance(NSAppearance::appearanceNamed(dark).as_deref());
        window.setBackgroundColor(Some(&color(look::CARD)));
        window.setTitlebarAppearsTransparent(true);
        window
    }

    /// Write the small window anew, after the click that asked for it is over: the button that was
    /// clicked goes away with the rest.
    fn fill(&self) {
        later(App::write);
    }

    fn write(&self) {
        if self.ivars().window.borrow().is_none() {
            return;
        }
        let choosing = self.ivars().choosing.get();
        self.write_from(Facts {
            allowed: CGPreflightScreenCaptureAccess(),
            chosen: clients::load().unwrap_or_default(),
            running: if choosing { clients::running() } else { Vec::new() },
            had_another: clients::had_another(),
        });
    }

    fn write_from(&self, facts: Facts) {
        let ivars = self.ivars();
        let Some(window) = ivars.window.borrow().clone() else { return };
        ivars.made_up.take();
        let main = self.mtm();
        let stack = NSStackView::stackViewWithViews(&NSArray::new(), main);
        stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        stack.setAlignment(NSLayoutAttribute::Leading);
        stack.setSpacing(12.0);
        stack.setEdgeInsets(NSEdgeInsets { top: 12.0, left: 24.0, bottom: 24.0, right: 24.0 });
        let add = |view: &NSView| stack.addArrangedSubview(view);
        let title = |text: &str, size| label(text, size, Face::Strong, look::HEAD, WIDE, main);
        let plain = |text: &str| label(text, 14.0, Face::Plain, look::BODY, WIDE, main);
        let loud = |text: &str| label(text, 14.0, Face::Strong, look::HEAD, WIDE, main);

        let practice =
            if ivars.choosing.get() { Practice::No } else { ivars.practice.borrow().clone() };
        let note = ivars.note.borrow().clone();
        let ready = facts.allowed && ivars.has_key.get() && note.is_empty();
        let next = if !ivars.targets.is_empty() {
            "copies it all and tells whoever the button names"
        } else {
            "copies it all"
        };
        let how = if ivars.has_key.get() {
            format!(
                "Press {} anywhere. Drag over what you mean or click it, and write. \
                 Enter closes a comment into its number; the next Enter {next}. Nark lives in \
                 the menu bar, you can close this window.",
                hotkey::NAME
            )
        } else {
            format!("{} is taken by another program. Use the icon in the menu bar.", hotkey::NAME)
        };
        match &practice {
            Practice::Page => {
                add(&title("What is wrong here?", 24.0));
                self.add_practice(&stack, facts.allowed);
            }
            Practice::Made(png) => {
                add(&title("That is all. Paste it to somebody.", 24.0));
                practice::picture(png, main).into_iter().for_each(|picture| add(&picture));
                if facts.allowed {
                    add(&title("For your own screen", 16.0));
                    add(&plain(&how));
                }
            }
            Practice::No => {
                add(&title(if ready { "Nark is ready" } else { "Nark" }, 24.0));
                if facts.allowed {
                    add(&plain(&how));
                }
            }
        }
        if !note.is_empty() {
            add(&loud(&note));
        }
        if !facts.allowed && !matches!(practice, Practice::Page) {
            self.add_permission(&stack, facts.had_another);
        }
        let never = "Never take a picture while one of these can be seen";
        if matches!(practice, Practice::Page) {
            // One thing at a time.
        } else if ivars.choosing.get() {
            add(&title(never, 16.0));
            self.add_boxes(&stack, facts.running);
        } else if facts.chosen.is_empty() {
            let quiet = "Is there a program that must never be in a picture? Choose it in the menu, \
                         under Never with These Programs…";
            add(&label(quiet, 12.0, Face::Plain, look::MUTED, WIDE, main));
        } else {
            let names: Vec<_> = facts.chosen.iter().map(|p| p.name.as_str()).collect();
            add(&title(never, 16.0));
            add(&plain(&names.join(", ")));
            add(&self.button("Change", sel!(changeList:)));
        }

        let top = window.frame();
        window.setContentView(Some(&stack));
        window.setContentSize(NSSize::new(WIDE + 48.0, stack.fittingSize().height));
        window.setFrameTopLeftPoint(NSPoint::new(top.origin.x, top.origin.y + top.size.height));
    }

    /// The made-up page and the way to a picture of it, and past it.
    fn add_practice(&self, stack: &NSStackView, allowed: bool) {
        let main = self.mtm();
        let add = |view: &NSView| stack.addArrangedSubview(view);
        let plain = |text: &str| label(text, 14.0, Face::Plain, look::BODY, WIDE, main);
        let page = practice::page(main);
        add(&page);
        *self.ivars().made_up.borrow_mut() = Some(page);
        let then = plain("then click it and write.");
        if self.ivars().has_key.get() {
            add(&beside(&[&practice::keys(main), &then], main));
        } else {
            add(&plain(&format!("{} is taken by another program, so press this:", hotkey::NAME)));
            add(&beside(&[&self.button("Take a Picture", sel!(take:)), &then], main));
        }
        add(&plain("Enter closes your comment, Enter again copies the picture."));
        let yet = if allowed { "" } else { " yet" };
        let small = format!("The page is made up. Of your own screen nothing is seen{yet}.");
        add(&label(&small, 12.0, Face::Plain, look::MUTED, WIDE, main));
        if !allowed {
            let past = self.button("I know this, let macOS ask", sel!(askMacOS:));
            past.setControlSize(NSControlSize::Small);
            add(&past);
        }
    }

    /// Every state in which macOS allows nothing yet, each with its way on.
    fn add_permission(&self, stack: &NSStackView, had_another: bool) {
        let main = self.mtm();
        let ivars = self.ivars();
        let add = |view: &NSView| stack.addArrangedSubview(view);
        let title = |text: &str| label(text, 16.0, Face::Strong, look::HEAD, WIDE, main);
        let plain = |text: &str| label(text, 14.0, Face::Plain, look::BODY, WIDE, main);
        let ask = self.button("Let macOS ask", sel!(askMacOS:));
        let asked = ivars.asked.get();
        if !asked && !ivars.asked_before.get() {
            add(&title("For your own screen"));
            add(&plain(
                "macOS asks you whether Nark may see it. Without that it can take no picture.",
            ));
            return add(&ask);
        }
        add(&title("Switch Nark on"));
        add(&plain(
            "In System Settings, under Privacy & Security, in the list of programs that may \
             record the screen. macOS tells an app only at its start, so Nark then has to be \
             opened again.",
        ));
        let settings = self.button("Open System Settings", sel!(openSettings:));
        let again = self.button("Quit and open again", sel!(again:));
        add(&beside(&[&settings, &again], main));
        if had_another {
            add(&plain(&format!(
                "Is it switched on there already? Then that is for the version before. Quit \
                 Nark, run this in Terminal and open Nark: {FORGET}"
            )));
        }
        if !asked {
            add(&plain("Is Nark not in that list? Then let macOS ask again."));
            add(&ask);
        }
    }

    fn add_boxes(&self, stack: &NSStackView, mut offered: Vec<Program>) {
        let main = self.mtm();
        let ivars = self.ivars();
        stack.addArrangedSubview(&label(
            "Tick what nobody else may see, like a password manager or a client's program; none is \
             fine too. This looks at programs, not at web pages inside a browser. A program that is \
             not here: open it, then click this window.",
            14.0,
            Face::Plain,
            look::BODY,
            WIDE,
            main,
        ));
        for program in &*ivars.ticked.borrow() {
            if !offered.contains(program) {
                offered.push(program.clone());
            }
        }
        let boxes: Vec<Retained<NSButton>> = offered
            .iter()
            .enumerate()
            .map(|(tag, program)| {
                // SAFETY: `tick:` exists and takes the box; `APP` keeps the target alive.
                let tick = unsafe {
                    NSButton::checkboxWithTitle_target_action(
                        &NSString::from_str(&program.name),
                        Some(self),
                        Some(sel!(tick:)),
                        main,
                    )
                };
                tick.setTag(tag as isize);
                let on = ivars.ticked.borrow().contains(program);
                tick.setState(if on { NSControlStateValueOn } else { NSControlStateValueOff });
                tick
            })
            .collect();
        let columns: Vec<_> = boxes
            .chunks(boxes.len().div_ceil(2).max(1))
            .map(|column| {
                let views: Vec<&NSView> = column.iter().map(|tick| &***tick as &NSView).collect();
                let column = NSStackView::stackViewWithViews(&NSArray::from_slice(&views), main);
                column.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
                column.setAlignment(NSLayoutAttribute::Leading);
                column
            })
            .collect();
        let columns: Vec<&NSView> = columns.iter().map(|column| &***column as &NSView).collect();
        let columns = NSStackView::stackViewWithViews(&NSArray::from_slice(&columns), main);
        columns.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
        columns.setAlignment(NSLayoutAttribute::Top);
        columns.setSpacing(32.0);
        stack.addArrangedSubview(&columns);
        *ivars.offered.borrow_mut() = offered;
        stack.addArrangedSubview(&self.button("Save this list", sel!(saveList:)));
    }

    fn button(&self, title: &str, action: Sel) -> Retained<NSButton> {
        // SAFETY: `App` has every action passed here, each taking the sender; `APP` keeps it alive.
        unsafe {
            NSButton::buttonWithTitle_target_action(
                &NSString::from_str(title),
                Some(self),
                Some(action),
                self.mtm(),
            )
        }
    }
}

/// Why no picture may be taken now, if so.
fn why_not(never: &[Program]) -> Option<String> {
    match clients::look(never) {
        Sight::Clear => None,
        Sight::Seen(name) => {
            Some(format!("No picture: {name} can be seen. Hide it or close its window first."))
        }
        Sight::Unknown(name) => {
            // The words of another program.
            let name: String = seen::seen_in_a_line(&name).chars().take(40).collect();
            Some(format!(
                "No picture: macOS does not say what {name} belongs to, so it might be one of yours."
            ))
        }
        Sight::Unreadable => Some(
            "No picture: macOS did not say which programs can be seen, so one of yours might be."
                .into(),
        ),
    }
}

fn beside(views: &[&NSView], main: MainThreadMarker) -> Retained<NSStackView> {
    let stack = NSStackView::stackViewWithViews(&NSArray::from_slice(views), main);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
    stack.setSpacing(12.0);
    stack
}

fn label(
    text: &str,
    size: f64,
    face: Face,
    rgb: u32,
    wide: f64,
    main: MainThreadMarker,
) -> Retained<NSTextField> {
    let label = NSTextField::wrappingLabelWithString(&NSString::from_str(text), main);
    label.setSelectable(false);
    label.setFont(Some(&font(size, face)));
    label.setTextColor(Some(&color(rgb)));
    label.setPreferredMaxLayoutWidth(wide);
    label
}
