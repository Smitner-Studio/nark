//! Nark in the menu bar: the key, the permission, the check for programs that must not be seen,
//! and everything the flow wants done that is not on the layer itself.

use crate::capture::{self, Image};
use crate::clients::{self, Program, Sight};
use crate::finish::{self, Finished};
use crate::hotkey::{self, Key};
use crate::layer::{self, Layer};
use crate::look::{self, Face, color, font};
use crate::teller::Teller;
use crate::{guard, log};
use agents::{Answer, Letter, Person, Target};
use dispatch2::DispatchQueue;
use flow::{Do, Flow, Input, State, Store, Take};
use marks::Origin;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameDarkAqua, NSApplication,
    NSApplicationActivationPolicy, NSApplicationDelegate, NSBackingStoreType, NSButton,
    NSControlStateValueOff, NSControlStateValueOn, NSEvent, NSEventMask, NSEventModifierFlags,
    NSLayoutAttribute, NSMenu, NSMenuDelegate, NSMenuItem, NSPopover, NSPopoverBehavior,
    NSRunningApplication, NSScreen, NSStackView, NSStatusBar, NSStatusItem, NSTextField,
    NSTextInputContextKeyboardSelectionDidChangeNotification, NSUserInterfaceLayoutOrientation,
    NSVariableStatusItemLength, NSView, NSViewController, NSWindow, NSWindowCollectionBehavior,
    NSWindowStyleMask, NSWorkspace, NSWorkspaceApplicationKey,
    NSWorkspaceDidActivateApplicationNotification,
};
use objc2_core_graphics::{CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess};
use objc2_foundation::{
    NSArray, NSBundle, NSDate, NSEdgeInsets, NSISO8601DateFormatOptions, NSISO8601DateFormatter,
    NSNotification, NSNotificationCenter, NSPoint, NSRect, NSRectEdge, NSSize, NSString,
    NSTimeZone,
};
use serde_json::Value;
use std::cell::{Cell, OnceCell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, channel};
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
/// The first moments after the key belong to the layer and the picture.
const AFTER_KEY: Duration = Duration::from_millis(400);
/// Takes the permission of an earlier build away, so that macOS asks for this one.
const FORGET: &str = "tccutil reset ScreenCapture studio.smitner.nark";

/// What the small window tells; the self-test makes its own.
struct Facts {
    allowed: bool,
    chosen: Vec<Program>,
    running: Vec<Program>,
    /// There was another version on this Mac before.
    had_another: bool,
}

struct Ivars {
    flow: RefCell<Flow>,
    /// One for each screen, made beforehand.
    layers: RefCell<Vec<Rc<Layer>>>,
    /// The one that is shown now, or was last.
    up: RefCell<Option<Rc<Layer>>>,
    image: RefCell<Option<Image>>,
    /// The pictures that can be opened again, with their numbers and those of their screens.
    kept: RefCell<Vec<(u64, Image, u32)>>,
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
    store: Option<Store>,
    item: OnceCell<Retained<NSStatusItem>>,
    notice: RefCell<Option<Retained<NSPopover>>>,
    window: RefCell<Option<Retained<NSWindow>>>,
    has_key: Cell<bool>,
    allowed: Cell<bool>,
    asked: Cell<bool>,
    /// An earlier start of the app has asked macOS already.
    asked_before: Cell<bool>,
    note: RefCell<String>,
    choosing: Cell<bool>,
    ticked: RefCell<Vec<Program>>,
    /// The programs of the boxes, by the tag of the box.
    offered: RefCell<Vec<Program>>,
}

/// Counts the presses of the key, so that nothing late lands on the next one.
static TURN: AtomicU64 = AtomicU64::new(0);

define_class!(
    // SAFETY: NSObject asks nothing of a subclass, and `App` has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    struct App;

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
            self.feed(Input::End);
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

        #[unsafe(method(openWindow:))]
        fn open_window(&self, _sender: Option<&AnyObject>) {
            self.show_window();
        }

        #[unsafe(method(askMacOS:))]
        fn ask_macos(&self, _sender: Option<&AnyObject>) {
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
    }
);

thread_local! {
    /// AppKit does not hold its delegate.
    static APP: RefCell<Option<Retained<App>>> = const { RefCell::new(None) };
}

fn app() -> Option<Retained<App>> {
    APP.with_borrow(Clone::clone)
}

/// Do something with the app on the main thread, after what runs there now.
fn later(work: impl FnOnce(&App) + Send + 'static) {
    DispatchQueue::main().exec_async(move || {
        if let Some(app) = app() {
            work(&app);
        }
    });
}

fn on_key(key: Key, ago: f64) {
    if let Some(app) = app() {
        match key {
            Key::Take => app.key(ago),
            Key::Escape => app.feed(Input::Escape),
        }
    }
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

fn millis(since: Instant) -> u128 {
    since.elapsed().as_millis()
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
    let this = App::new(targets, main);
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

/// A state of the small window, for the self-test.
#[derive(Clone, Copy, Default)]
pub struct Shown {
    pub allowed: bool,
    pub asked: bool,
    pub asked_before: bool,
    pub choosing: bool,
}

/// For the self-test: the small window with made-up programs and off the screen.
pub fn small_window(shown: Shown, main: MainThreadMarker) -> Retained<NSWindow> {
    let this = App::new(Vec::new(), main);
    let window = this.new_window();
    *this.ivars().window.borrow_mut() = Some(window.clone());
    this.ivars().has_key.set(true);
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

/// For the self-test: whether presses in other programs are heard at rest, after the key, and after
/// Esc. This app has no layers, so nothing is shown.
pub fn hears_presses(take: Take, main: MainThreadMarker) -> [bool; 3] {
    let this = App::new(Vec::new(), main);
    let heard = || this.ivars().presses.borrow().is_some();
    let rest = heard();
    this.feed(Input::Key(take));
    let up = heard();
    this.feed(Input::Escape);
    [rest, up, heard()]
}

/// For the self-test: the notice at the menu bar, in a window that is never shown.
pub fn notice_window(words: &str, main: MainThreadMarker) -> Retained<NSWindow> {
    let window = App::new(Vec::new(), main).new_window();
    let notice = notice(words, main);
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
    fn new(targets: Vec<Target>, main: MainThreadMarker) -> Retained<App> {
        let store = clients::home().map(Store::new);
        let memory = store.as_ref().map(|store| store.memory(&targets)).unwrap_or_default();
        let first = targets.iter().find_map(|target| Some((target.place, target.first.clone()?)));
        let this = App::alloc(main).set_ivars(Ivars {
            flow: RefCell::new(Flow::new(!targets.is_empty(), first, memory)),
            layers: RefCell::default(),
            up: RefCell::default(),
            image: RefCell::default(),
            kept: RefCell::default(),
            finished: RefCell::default(),
            teller: OnceCell::new(),
            presses: RefCell::default(),
            said_busy: Cell::default(),
            never: RefCell::default(),
            targets: targets.into(),
            store,
            item: OnceCell::new(),
            notice: RefCell::default(),
            window: RefCell::default(),
            has_key: Cell::default(),
            allowed: Cell::default(),
            asked: Cell::default(),
            asked_before: Cell::new(clients::has_asked()),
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
        layer::set_hearer(|input| {
            if let Some(app) = app() {
                app.feed(input);
            }
        });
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
        if ivars.never.borrow().is_none() {
            self.note("Your list of programs cannot be read. Please choose them anew.");
            self.choose();
            self.show_window();
        } else if !allowed || !ivars.note.borrow().is_empty() || clients::count() == 0 {
            self.show_window();
        }
    }

    fn watch(&self) {
        // SAFETY: both actions take the notification, and the app lives to the end.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                self,
                sel!(keyboardChanged:),
                Some(NSTextInputContextKeyboardSelectionDidChangeNotification),
                None,
            );
            NSWorkspace::sharedWorkspace().notificationCenter().addObserver_selector_name_object(
                self,
                sel!(programCame:),
                Some(NSWorkspaceDidActivateApplicationNotification),
                None,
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
        let ivars = self.ivars();
        if *ivars.flow.borrow().state() != State::Waiting {
            return self.feed(Input::End);
        }
        let Some(never) = ivars.never.borrow().clone() else {
            self.choose();
            return self.show_window();
        };
        if !self.allowed() {
            return self.show_window();
        }
        if let Some(why) = why_not(&never) {
            return self.say(&why);
        }
        let checked = millis(began);
        let mouse = NSEvent::mouseLocation();
        let Some(layer) = self.layer_at(mouse) else {
            return self.say("No picture: macOS does not say where the pointer is.");
        };
        let program = NSWorkspace::sharedWorkspace().frontmostApplication();
        let take = Take {
            frame: layer.frame,
            program: program
                .and_then(|p| p.localizedName())
                .map(|name| seen::seen_in_a_line(&name.to_string())),
            taken_at: time_now(),
        };
        let turn = TURN.fetch_add(1, SeqCst) + 1;
        let frame = layer.frame;
        let display = layer.display;
        *ivars.up.borrow_mut() = Some(layer);
        self.feed(Input::Key(take));
        let shown = millis(began);
        capture::take(
            display,
            frame.width_px as usize,
            frame.height_px as usize,
            Box::new(move |image| {
                let there = millis(began);
                later(move |app| {
                    app.pictured(turn, image);
                    let laid = millis(began);
                    log::line(&format!(
                        "check {checked} ms, layer {shown} ms, picture {there} ms, shown {laid} ms"
                    ));
                });
            }),
        );
        self.ask_people(AFTER_KEY);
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

    fn pictured(&self, turn: u64, image: Result<Image, String>) {
        let ivars = self.ivars();
        let waits = matches!(ivars.flow.borrow().state(), State::Open | State::Choosing);
        if turn != TURN.load(SeqCst) || !waits {
            return;
        }
        // Look once more: what was not there a moment ago may be in the picture.
        let never = ivars.never.borrow().clone().unwrap_or_default();
        let image = match why_not(&never) {
            Some(why) => Err(format!("{why} The one just taken is thrown away.")),
            None => image.map_err(|why| format!("No picture: {why}.")),
        };
        let result = image.map(|image| {
            if let Some(layer) = &*ivars.up.borrow() {
                layer.picture(Some(&image));
            }
            *ivars.image.borrow_mut() = Some(image);
        });
        self.feed(Input::Picture(result));
        self.find_edges();
    }

    /// Beside the owner's hand: until the edges are there, a frame simply follows it.
    fn find_edges(&self) {
        let ivars = self.ivars();
        let frame = ivars.up.borrow().as_ref().map(|layer| layer.frame);
        let (Some(frame), Some(image)) = (frame, ivars.image.borrow().clone()) else { return };
        let picture = ivars.flow.borrow().picture();
        std::thread::spawn(move || {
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
        let last = ivars.flow.borrow().last();
        let of = |kept: &&(u64, Image, u32)| Some(kept.0) == last;
        let Some(display) = ivars.kept.borrow().iter().find(of).map(|kept| kept.2) else {
            return;
        };
        let layer = ivars.layers.borrow().iter().find(|layer| layer.display == display).cloned();
        let Some(layer) = layer else {
            return self.say("The screen of the last one is not there now.");
        };
        TURN.fetch_add(1, SeqCst);
        *ivars.up.borrow_mut() = Some(layer);
        self.feed(Input::OpenLast);
        self.find_edges();
    }

    fn feed(&self, input: Input) {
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
            guard::down();
            hotkey::hold_escape(false);
            if let Some(layer) = &*self.ivars().up.borrow() {
                layer.lower();
            }
            self.sign(false);
        }
        for act in to_do {
            self.act(act);
        }
        self.tell_state();
        let up = *self.ivars().flow.borrow().state() != State::Waiting;
        self.hear_presses(up);
    }

    /// scripts/install.sh asks for this before it puts a new version in the place of this one.
    fn tell_state(&self) {
        let ivars = self.ivars();
        let busy = {
            let flow = ivars.flow.borrow();
            *flow.state() != State::Waiting || flow.is_sending()
        };
        if ivars.said_busy.replace(Some(busy)) != Some(busy)
            && let Err(e) = clients::note_state(busy)
        {
            eprintln!("nark: whether it is busy is not kept: {e}");
        }
    }

    fn act(&self, act: Do) {
        let ivars = self.ivars();
        let up = ivars.up.borrow().clone();
        match act {
            Do::Show => {
                if let Some(layer) = up {
                    let learning = clients::count() < LEARNING;
                    layer.clear(!capture::leaves_out_ourselves(), learning);
                    self.raise(&layer);
                }
            }
            Do::ShowLast(picture) => {
                let mut kept = ivars.kept.borrow_mut();
                let at = kept.iter().position(|kept| kept.0 == picture);
                if let (Some(layer), Some(at)) = (up, at) {
                    let (_, image, _) = kept.remove(at);
                    layer.clear(false, false);
                    layer.picture(Some(&image));
                    *ivars.image.borrow_mut() = Some(image);
                    self.raise(&layer);
                }
            }
            Do::Finish { crop, marks } => {
                let Some(frame) = up.map(|layer| layer.frame) else { return };
                let Some(image) = ivars.image.borrow().clone() else { return };
                let (picture, when, program) = {
                    let flow = ivars.flow.borrow();
                    let taken = flow.take();
                    (flow.picture(), flow::when(&taken.taken_at), taken.program.clone())
                };
                finish::clipboard();
                let (ready, finished) = channel();
                *ivars.finished.borrow_mut() = Some(finished);
                // On a thread of its own: the main one has a picture to move.
                std::thread::spawn(move || {
                    let origin = Origin { when: when.as_deref(), program: program.as_deref() };
                    let done = finish::render(&image, frame, &marks, crop, &origin);
                    let marked = done.as_ref().map(|done| done.marked.clone());
                    // Nobody listens if there is no letter.
                    let _ = ready.send(done);
                    later(move |app| {
                        let done = marked.is_some_and(|marked| finish::copy(&marked));
                        app.feed(Input::Copied { picture, done });
                    });
                    clients::count_one();
                });
            }
            Do::Send { picture, to, text, data } => self.send(picture, to, text, data),
            Do::Told(words) => self.say(&words),
            Do::NotTold(why) => {
                if let Some(teller) = ivars.teller.get() {
                    teller.refuse();
                }
                self.say_for(&why, NOT_TOLD);
            }
            Do::Leave { kept } => {
                let image = ivars.image.take();
                if let (Some(picture), Some(layer), Some(image)) = (kept, &up, image) {
                    ivars.kept.borrow_mut().push((picture, image, layer.display));
                }
                let flow = ivars.flow.borrow();
                ivars.kept.borrow_mut().retain(|kept| flow.keeps(kept.0));
                drop(flow);
                if let Some(layer) = up {
                    layer.clear(true, false);
                }
                // What macOS lists may have changed; the next time must not wait for it. Without
                // the permission it would ask for that now.
                if self.allowed() {
                    capture::warm();
                }
                later(|app| {
                    clients::warm(app.ivars().never.borrow().as_deref().unwrap_or_default());
                });
            }
            Do::Say(words) => self.say(&words),
            act => {
                if let Some(layer) = up {
                    layer.act(&act, &ivars.flow.borrow().view());
                }
            }
        }
    }

    fn raise(&self, layer: &Layer) {
        guard::up(|| later(|app| app.feed(Input::End)));
        hotkey::hold_escape(true);
        layer.raise();
        self.sign(true);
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
        std::thread::spawn(move || {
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
                app.feed(Input::Sent { picture, answer });
                let Ivars { store, flow, targets, .. } = app.ivars();
                if let Some(store) = store
                    && let Err(e) = store.save(flow.borrow().memory(), targets)
                {
                    eprintln!("nark: who was sent to last is not kept: {e}");
                }
            });
        });
    }

    /// Ask who is there, now and as long as the layer stands. Nobody waits for the answer.
    fn ask_people(&self, first_wait: Duration) {
        let turn = TURN.load(SeqCst);
        // Each on its own: a list that is slow or away holds up nobody else.
        for target in 0..self.ivars().targets.len() {
            let targets = self.ivars().targets.clone();
            std::thread::spawn(move || {
                std::thread::sleep(first_wait);
                loop {
                    match agents::ask(&targets[target]) {
                        Ok(people) => {
                            later(move |app| app.feed(Input::People { target, people }));
                        }
                        Err(why) => eprintln!("nark: the list of agents: {why}"),
                    }
                    std::thread::sleep(ASK_AGAIN);
                    if turn != TURN.load(SeqCst) || !guard::is_up() {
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
            button.setToolTip(Some(&NSString::from_str("Nark: Command+Shift+Y")));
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
        menu.addItem(&NSMenuItem::separatorItem(main));
        add("Never with These Programs…", Some(sel!(neverWith:)), "", true);
        let psst = add("Say Psst", Some(sel!(psst:)), "", true);
        psst.setState(if is_quiet() { NSControlStateValueOff } else { NSControlStateValueOn });
        if !CGPreflightScreenCaptureAccess() {
            add("macOS Has to Allow It…", Some(sel!(openWindow:)), "", true);
        }
        menu.addItem(&NSMenuItem::separatorItem(main));
        add(&version(), None, "", false).setAttributedTitle(Some(&look::hint(&version(), 11.0)));
        menu.addItem(&entry("Quit Nark", Some(sel!(terminate:)), "q", None, main));
    }

    /// One line at the menu bar icon, for a few seconds. It takes no keyboard.
    fn say(&self, words: &str) {
        self.say_for(words, NOTICE);
    }

    fn say_for(&self, words: &str, how_long: Duration) {
        let main = self.mtm();
        let ivars = self.ivars();
        if let Some(before) = ivars.notice.take() {
            before.close();
        }
        let Some(button) = ivars.item.get().and_then(|item| item.button(main)) else { return };
        let stack = notice(words, main);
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

        let ready = facts.allowed && ivars.has_key.get() && ivars.note.borrow().is_empty();
        add(&title(if ready { "Nark is ready" } else { "Nark" }, 24.0));
        let next = if !ivars.targets.is_empty() {
            "copies it all and tells whoever the button names"
        } else {
            "copies it all"
        };
        add(&plain(&if ivars.has_key.get() {
            format!(
                "Press Command+Shift+Y anywhere. Drag over what you mean or click it, and write. \
                 Enter closes a comment into its number; the next Enter {next}. Nark lives in \
                 the menu bar, you can close this window."
            )
        } else {
            "Command+Shift+Y is taken by another program. Use the icon in the menu bar.".into()
        }));
        let note = ivars.note.borrow().clone();
        if !note.is_empty() {
            add(&loud(&note));
        }
        if !facts.allowed {
            self.add_permission(&stack, facts.had_another);
        }
        let never = "Never take a picture while one of these can be seen";
        if ivars.choosing.get() {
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
            add(&title("Allow it first"));
            add(&plain(
                "This button makes macOS ask whether Nark may record the screen. It needs that \
                 to take a picture.",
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
            add(&plain("Is Nark not in that list? Then let macOS ask once more."));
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
        Sight::Unreadable => Some(
            "No picture: macOS did not say which programs can be seen, so one of yours might be."
                .into(),
        ),
    }
}

/// What a notice at the menu bar holds.
fn notice(words: &str, main: MainThreadMarker) -> Retained<NSStackView> {
    let label = label(words, 14.0, Face::Plain, look::HEAD, 300.0, main);
    let stack = NSStackView::stackViewWithViews(&NSArray::from_slice(&[&*label as &NSView]), main);
    stack.setEdgeInsets(NSEdgeInsets { top: 10.0, left: 14.0, bottom: 10.0, right: 14.0 });
    stack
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
