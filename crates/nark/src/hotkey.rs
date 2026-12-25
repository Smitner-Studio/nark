//! Command+Shift+Y for the whole Mac, and Esc while the layer is up, through Carbon: it needs no
//! permission.

use std::cell::Cell;
use std::ffi::c_void;
use std::ptr::null_mut;

/// The key as a person reads it, wherever it is named.
pub const NAME: &str = "Command+Shift+Y";

#[repr(C)]
#[derive(Clone, Copy)]
struct EventTypeSpec {
    class: u32,
    kind: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct EventHotKeyId {
    signature: u32,
    id: u32,
}

type Handler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {}
#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(
        target: *mut c_void,
        handler: Handler,
        count: usize,
        list: *const EventTypeSpec,
        data: *mut c_void,
        out: *mut *mut c_void,
    ) -> i32;
    fn RegisterEventHotKey(
        code: u32,
        modifiers: u32,
        id: EventHotKeyId,
        target: *mut c_void,
        options: u32,
        out: *mut *mut c_void,
    ) -> i32;
    fn UnregisterEventHotKey(key: *mut c_void) -> i32;
    fn GetEventParameter(
        event: *mut c_void,
        name: u32,
        kind: u32,
        kind_out: *mut u32,
        room: usize,
        size_out: *mut usize,
        out: *mut c_void,
    ) -> i32;
    fn GetEventTime(event: *mut c_void) -> f64;
    fn GetCurrentEventTime() -> f64;
    static kTISPropertyUnicodeKeyLayoutData: *const c_void;
    fn TISCopyCurrentASCIICapableKeyboardLayoutInputSource() -> *mut c_void;
    fn TISGetInputSourceProperty(source: *mut c_void, key: *const c_void) -> *const c_void;
    fn CFDataGetBytePtr(data: *const c_void) -> *const u8;
    fn CFRelease(object: *const c_void);
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(
        layout: *const c_void,
        code: u16,
        action: u16,
        modifiers: u32,
        keyboard: u32,
        options: u32,
        dead: *mut u32,
        room: usize,
        length: *mut usize,
        out: *mut u16,
    ) -> i32;
}

const KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
const HOT_KEY_PRESSED: u32 = 5;
const COMMAND: u32 = 1 << 8;
const SHIFT: u32 = 1 << 9;
const EXCLUSIVE: u32 = 1;
const Y_ON_A_US_KEYBOARD: u32 = 16;
const ESC: u32 = 53;
const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");
const HOT_KEY_ID: u32 = u32::from_be_bytes(*b"hkid");

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Take = 1,
    Escape,
}

/// Called with the key and how many seconds ago macOS saw it go down.
type Call = fn(Key, f64);

thread_local! {
    static PRESSED: Cell<Option<Call>> = const { Cell::new(None) };
    static TAKE: Cell<*mut c_void> = const { Cell::new(null_mut()) };
    static ESCAPE: Cell<*mut c_void> = const { Cell::new(null_mut()) };
}

extern "C" fn pressed(_: *mut c_void, event: *mut c_void, _: *mut c_void) -> i32 {
    let mut id = EventHotKeyId { signature: 0, id: 0 };
    // SAFETY: Carbon gives a hot key event, whose direct object is the id it was registered with.
    let ago = unsafe {
        GetEventParameter(
            event,
            DIRECT_OBJECT,
            HOT_KEY_ID,
            null_mut(),
            size_of::<EventHotKeyId>(),
            null_mut(),
            (&raw mut id).cast(),
        );
        GetCurrentEventTime() - GetEventTime(event)
    };
    let key = if id.id == Key::Escape as u32 { Key::Escape } else { Key::Take };
    if let Some(call) = PRESSED.get() {
        call(key, ago);
    }
    0
}

/// Take the key, or take it again after the keyboard layout changed. False if macOS refuses.
/// Main thread only.
pub fn register(call: Call) -> bool {
    if PRESSED.replace(Some(call)).is_none() {
        let spec = EventTypeSpec { class: KEYBOARD, kind: HOT_KEY_PRESSED };
        // SAFETY: Carbon's own call, on the main thread; `pressed` lives as long as the program.
        let status = unsafe {
            let target = GetApplicationEventTarget();
            InstallEventHandler(target, pressed, 1, &spec, null_mut(), null_mut())
        };
        if status != 0 {
            PRESSED.set(None);
            return false;
        }
    }
    let_go(TAKE.replace(null_mut()));
    let key = hold(Key::Take, key_for_y(), COMMAND | SHIFT);
    TAKE.set(key);
    !key.is_null()
}

/// While the layer is up Esc comes here whoever has the keyboard, so that it always ends it.
pub fn hold_escape(on: bool) {
    let_go(ESCAPE.replace(null_mut()));
    if on {
        ESCAPE.set(hold(Key::Escape, ESC, 0));
    }
}

fn hold(which: Key, code: u32, modifiers: u32) -> *mut c_void {
    let id = EventHotKeyId { signature: u32::from_be_bytes(*b"nark"), id: which as u32 };
    let mut key = null_mut();
    // SAFETY: Carbon's own call with a target it gave us, on the main thread.
    let status = unsafe {
        let target = GetApplicationEventTarget();
        RegisterEventHotKey(code, modifiers, id, target, EXCLUSIVE, &mut key)
    };
    if status == 0 { key } else { null_mut() }
}

fn let_go(key: *mut c_void) {
    if !key.is_null() {
        // SAFETY: `key` came from `hold` and is let go once.
        unsafe { UnregisterEventHotKey(key) };
    }
}

/// The key that types a "y". It is in another place on a German keyboard, where the US place is
/// Z, and Command+Shift+Z is Redo in every program.
fn key_for_y() -> u32 {
    // SAFETY: the layout belongs to `source`, which is let go only after its last use.
    unsafe {
        let source = TISCopyCurrentASCIICapableKeyboardLayoutInputSource();
        if source.is_null() {
            return Y_ON_A_US_KEYBOARD;
        }
        let data = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
        let mut found = Y_ON_A_US_KEYBOARD;
        if !data.is_null() {
            let layout = CFDataGetBytePtr(data).cast();
            let types_y = |code: u16| {
                let (mut dead, mut length, mut out) = (0, 0, [0_u16; 4]);
                let status = UCKeyTranslate(
                    layout,
                    code,
                    0,
                    0,
                    u32::from(LMGetKbdType()),
                    1,
                    &mut dead,
                    out.len(),
                    &mut length,
                    out.as_mut_ptr(),
                );
                status == 0 && length == 1 && out[0] == u16::from(b'y')
            };
            // Above 50 come the number pad and the function keys.
            if let Some(code) = (0..=50).find(|&code| types_y(code)) {
                found = u32::from(code);
            }
        }
        CFRelease(source);
        found
    }
}
