//! The picture of one screen, through ScreenCaptureKit, straight into memory. What macOS lists as
//! shareable is fetched beforehand and kept, since asking for it is the slow part.
//!
//! Nothing in here may run before the owner has allowed recording: macOS would ask by itself.

use block2::{Block, RcBlock};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool, VerificationError};
use objc2::{class, msg_send, sel};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::CGImage;
use objc2_foundation::{NSArray, NSError};
use std::ffi::CStr;
use std::ptr::NonNull;
use std::sync::Mutex;

#[link(name = "ScreenCaptureKit", kind = "framework")]
unsafe extern "C" {}

/// A whole screen, at its full number of pixels.
#[derive(Clone)]
pub struct Image(pub CFRetained<CGImage>);

// SAFETY: a CGImage does not change after it is made and may be used from any thread.
unsafe impl Send for Image {}

struct Content {
    all: Retained<AnyObject>,
    /// This app, to leave its own windows out.
    this: Option<Retained<AnyObject>>,
}

// SAFETY: SCShareableContent and what it lists are read-only once handed out, and ScreenCaptureKit
// hands them out on threads of its own.
unsafe impl Send for Content {}

static CONTENT: Mutex<Option<Content>> = Mutex::new(None);

pub type Done = Box<dyn FnOnce(Result<Image, String>) + Send>;

/// Fetch the list anew, in the background.
pub fn warm() {
    fetch(|_| {});
}

/// Whether the picture will leave out this app's own windows. If not, the layer must not draw
/// anything before the picture is there.
pub fn leaves_out_ourselves() -> bool {
    CONTENT.lock().is_ok_and(|content| content.as_ref().is_some_and(|c| c.this.is_some()))
}

/// Take the picture of `display`; `done` runs on another thread.
pub fn take(display: u32, width: usize, height: usize, done: Done) {
    std::thread::spawn(move || {
        if let Some(filter) = filter(display) {
            return shoot(&filter, width, height, done);
        }
        // Never fetched, or the screen is new since then.
        fetch(move |why| match filter(display) {
            Some(filter) => shoot(&filter, width, height, done),
            None => done(Err(why.unwrap_or_else(|| "macOS does not list this screen".into()))),
        });
    });
}

fn fetch(then: impl FnOnce(Option<String>) + Send + 'static) {
    let then = Mutex::new(Some(then));
    let block = RcBlock::new(move |all: *mut AnyObject, error: *mut NSError| {
        // SAFETY: ScreenCaptureKit gives an object or nil, alive for the length of this call.
        let (all, why) = unsafe { (Retained::retain(all), said(error)) };
        if let (Some(all), Ok(mut content)) = (all, CONTENT.lock()) {
            // SAFETY: `applications` is a list of SCRunningApplication.
            let apps: Retained<NSArray<AnyObject>> = unsafe { msg_send![&all, applications] };
            let me = std::process::id() as i32;
            let this = apps.iter().find(|app| {
                // SAFETY: SCRunningApplication has a `processID`, a pid_t.
                let pid: i32 = unsafe { msg_send![&**app, processID] };
                pid == me
            });
            *content = Some(Content { all, this });
        }
        if let Some(then) = then.lock().ok().and_then(|mut then| then.take()) {
            then(why);
        }
    });
    // SAFETY: the selector and its block are as ScreenCaptureKit's header has them.
    unsafe {
        let _: () = msg_send![
            class!(SCShareableContent),
            getShareableContentExcludingDesktopWindows: false,
            onScreenWindowsOnly: false,
            completionHandler: &*block,
        ];
    }
}

/// Everything on `display` without this app.
fn filter(display: u32) -> Option<Retained<AnyObject>> {
    let content = CONTENT.lock().ok()?;
    let content = content.as_ref()?;
    // SAFETY: the selectors and their types are as ScreenCaptureKit's header has them.
    unsafe {
        let displays: Retained<NSArray<AnyObject>> = msg_send![&content.all, displays];
        let display = displays.iter().find(|d| {
            let id: u32 = msg_send![&**d, displayID];
            id == display
        })?;
        let this: Vec<&AnyObject> = content.this.iter().map(|app| &**app).collect();
        let filter: Allocated<AnyObject> = msg_send![class!(SCContentFilter), alloc];
        msg_send![
            filter,
            initWithDisplay: &*display,
            excludingApplications: &*NSArray::from_slice(&this),
            exceptingWindows: &*NSArray::<AnyObject>::new(),
        ]
    }
}

fn shoot(filter: &AnyObject, width: usize, height: usize, done: Done) {
    const BEST: isize = 1;
    let done = Mutex::new(Some(done));
    let block = RcBlock::new(move |image: *mut CGImage, error: *mut NSError| {
        // SAFETY: ScreenCaptureKit gives an image or null, alive for the length of this call.
        let image = NonNull::new(image).map(|image| Image(unsafe { CFRetained::retain(image) }));
        // SAFETY: as above, for the error.
        let why = unsafe { said(error) };
        if let Some(done) = done.lock().ok().and_then(|mut done| done.take()) {
            done(image.ok_or_else(|| why.unwrap_or_else(|| "macOS gave none".into())));
        }
    });
    // SAFETY: the selectors and their types are as ScreenCaptureKit's header has them.
    unsafe {
        let how: Retained<AnyObject> = msg_send![class!(SCStreamConfiguration), new];
        let _: () = msg_send![&how, setWidth: width];
        let _: () = msg_send![&how, setHeight: height];
        let _: () = msg_send![&how, setShowsCursor: false];
        let _: () = msg_send![&how, setCaptureResolution: BEST];
        let _: () = msg_send![
            class!(SCScreenshotManager),
            captureImageWithFilter: filter,
            configuration: &*how,
            completionHandler: &*block,
        ];
    }
}

/// # Safety
///
/// `error` is null or an NSError that is alive.
unsafe fn said(error: *mut NSError) -> Option<String> {
    // SAFETY: as this function asks.
    unsafe { error.as_ref() }.map(|error| error.localizedDescription().to_string())
}

/// Whether this macOS has everything used above, with the types used above. It asks for nothing
/// and takes no picture.
pub fn check() -> Result<(), String> {
    type Listed = Block<dyn Fn(*mut AnyObject, *mut NSError)>;
    type Taken = Block<dyn Fn(*mut CGImage, *mut NSError)>;
    type Object = *mut AnyObject;
    let there = |name: &CStr| AnyClass::get(name).ok_or(format!("macOS has no {name:?}"));
    let fine = |r: Result<(), VerificationError>| r.map_err(|e| e.to_string());
    let content = there(c"SCShareableContent")?;
    fine(content.metaclass().verify_sel::<(Bool, Bool, &Listed), ()>(sel!(
        getShareableContentExcludingDesktopWindows:onScreenWindowsOnly:completionHandler:
    )))?;
    fine(content.verify_sel::<(), Object>(sel!(displays)))?;
    fine(content.verify_sel::<(), Object>(sel!(applications)))?;
    fine(there(c"SCDisplay")?.verify_sel::<(), u32>(sel!(displayID)))?;
    fine(there(c"SCRunningApplication")?.verify_sel::<(), i32>(sel!(processID)))?;
    fine(there(c"SCContentFilter")?.verify_sel::<(Object, Object, Object), Object>(sel!(
        initWithDisplay:excludingApplications:exceptingWindows:
    )))?;
    let how = there(c"SCStreamConfiguration")?;
    fine(how.verify_sel::<(usize,), ()>(sel!(setWidth:)))?;
    fine(how.verify_sel::<(usize,), ()>(sel!(setHeight:)))?;
    fine(how.verify_sel::<(Bool,), ()>(sel!(setShowsCursor:)))?;
    fine(how.verify_sel::<(isize,), ()>(sel!(setCaptureResolution:)))?;
    let manager = there(c"SCScreenshotManager")?.metaclass();
    fine(manager.verify_sel::<(Object, Object, &Taken), ()>(sel!(
        captureImageWithFilter:configuration:completionHandler:
    )))
}
