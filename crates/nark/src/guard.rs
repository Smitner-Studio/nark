//! The layer lies over a whole screen, so it must never outlive its use. A thread of its own
//! watches it: if the main thread hangs, the only sure way to take a window away is to end the
//! process it belongs to.

use dispatch2::DispatchQueue;
use objc2_core_graphics::{CGEventSource, CGEventSourceStateID};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

const LOOK: Duration = Duration::from_millis(100);
/// So long may the main thread be busy while the layer is up.
const HANGS: u64 = 5_000;
/// Esc is held down and the main thread has not reacted for so long.
const ESC_IGNORED: u64 = 700;
const LONGEST: u64 = 10 * 60 * 1000;
const ESC: u16 = 53;

/// What the program ends with when it is ended here: a number nothing else ends with.
pub const ENDED: i32 = 86;

static UP: AtomicBool = AtomicBool::new(false);
static WAITING: AtomicBool = AtomicBool::new(false);
static BEAT: AtomicU64 = AtomicU64::new(0);
static SINCE: AtomicU64 = AtomicU64::new(0);
static WATCHER: OnceLock<Thread> = OnceLock::new();

fn now() -> u64 {
    static BEGAN: OnceLock<Instant> = OnceLock::new();
    BEGAN.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// The layer is about to be shown. `too_long` runs on the main thread after ten minutes.
pub fn up(too_long: fn()) {
    SINCE.store(now(), SeqCst);
    BEAT.store(now(), SeqCst);
    WAITING.store(false, SeqCst);
    UP.store(true, SeqCst);
    WATCHER.get_or_init(|| thread::spawn(move || watch(too_long)).thread().clone()).unpark();
}

pub fn down() {
    UP.store(false, SeqCst);
}

fn watch(too_long: fn()) {
    let mut told = false;
    loop {
        if !UP.load(SeqCst) {
            told = false;
            thread::park();
            continue;
        }
        if !WAITING.swap(true, SeqCst) {
            DispatchQueue::main().exec_async(|| {
                BEAT.store(now(), SeqCst);
                WAITING.store(false, SeqCst);
            });
        }
        thread::sleep(LOOK);
        let quiet = now().saturating_sub(BEAT.load(SeqCst));
        let stood = now().saturating_sub(SINCE.load(SeqCst));
        let esc = || CGEventSource::key_state(CGEventSourceStateID::HIDSystemState, ESC);
        let hangs = quiet > HANGS || (quiet > ESC_IGNORED && esc()) || stood > LONGEST + HANGS;
        if hangs && UP.load(SeqCst) {
            end();
        }
        if stood > LONGEST && !told {
            told = true;
            DispatchQueue::main().exec_async(too_long);
        }
    }
}

/// End the process at once, and have the app opened again. With a word behind its name it was no app
/// but a test, and nothing is opened.
fn end() -> ! {
    unsafe extern "C" {
        fn _exit(code: i32) -> !;
    }
    let is_the_app = std::env::args_os().len() == 1;
    let bundle = std::env::current_exe().ok().filter(|_| is_the_app).and_then(|exe| {
        let bundle = exe.ancestors().nth(3)?;
        (bundle.extension()? == "app").then(|| bundle.to_owned())
    });
    if let Some(bundle) = bundle {
        let _ = std::process::Command::new("/bin/sh")
            .args(["-c", "sleep 1; exec /usr/bin/open \"$0\""])
            .arg(bundle)
            .spawn();
    }
    // SAFETY: nothing of this process is needed any more, least of all its windows.
    unsafe { _exit(ENDED) }
}

pub fn is_up() -> bool {
    UP.load(SeqCst)
}
