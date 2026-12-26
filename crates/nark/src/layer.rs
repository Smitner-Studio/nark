//! The layer over one screen: clear at first, so that the live screen shows through, then the
//! picture that was taken meanwhile. It is made beforehand and only ordered in when the key goes
//! down. It takes the keyboard without making this app the active one, so the program from before
//! has it again the moment the layer goes.

use crate::button::{ButtonView, NamesView};
use crate::capture::Image;
use crate::look::{self, color};
use crate::motion;
use crate::note::{self, NoteView};
use crate::paint::{
    self, Pose, area, both, grown, inside, keys, keys_wide, meet, plate, reach, rect, shape,
};
use crate::ticker::Ticker;
use flow::{Do, Input, State, Tag, View};
use marks::{Frame, Point, Rect, Shape, point};
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameDarkAqua, NSApplication,
    NSBackingStoreType, NSColor, NSControl, NSControlTextEditingDelegate, NSCursor, NSEvent,
    NSEventModifierFlags, NSPanel, NSResponder, NSScreen, NSStandardKeyBindingResponding,
    NSTextField, NSTextFieldDelegate, NSTextView, NSTrackingArea, NSTrackingAreaOptions, NSView,
    NSViewLayerContentsRedrawPolicy, NSWindow, NSWindowAnimationBehavior,
    NSWindowCollectionBehavior, NSWindowDelegate, NSWindowStyleMask,
};
use objc2_core_graphics::{CGColor, CGImage};
use objc2_foundation::{NSNotification, NSNumber, NSPoint, NSRect, NSSize, NSString};
use std::cell::{Cell, OnceCell, RefCell};
use std::ffi::{c_char, c_void};
use std::time::Instant;

/// Above the menu bar (24) and the Dock (20), and one below pop-ups (101): programs for dictation
/// show themselves there, and a comment can be spoken.
const LEVEL: isize = 100;
/// The colour of the dark sheet.
pub const DARK: u32 = 0x0C0E0F;
/// How far from an edge, in points, a press still takes it.
const NEAR: f32 = 8.0;

const ESC: u16 = 53;
const RETURN: u16 = 36;
const ENTER: u16 = 76;
const BACKSPACE: u16 = 51;
const DELETE: u16 = 117;
const TAB: u16 = 48;
const UP: u16 = 126;
const DOWN: u16 = 125;

thread_local! {
    static HEARS: Cell<Option<fn(Input)>> = const { Cell::new(None) };
}

/// Who gets what the mouse and the keyboard do on a layer.
pub fn set_hearer(hears: fn(Input)) {
    HEARS.set(Some(hears));
}

pub fn hear(input: Input) {
    if let Some(hears) = HEARS.get() {
        hears(input);
    }
}

/// Option held: the frame is not to be caught by any edge.
pub fn is_free(event: &NSEvent) -> bool {
    event.modifierFlags().contains(NSEventModifierFlags::Option)
}

fn enter(event: Option<&NSEvent>) -> Input {
    let held = event.is_some_and(|event| {
        event.r#type() == objc2_app_kit::NSEventType::KeyDown && event.isARepeat()
    });
    Input::Enter { held, at: Instant::now() }
}

fn letter(event: &NSEvent) -> String {
    event.charactersIgnoringModifiers().map(|c| c.to_string().to_lowercase()).unwrap_or_default()
}

define_class!(
    // SAFETY: a panel may be subclassed, and `Cover` has no `Drop`.
    #[unsafe(super(NSPanel, NSWindow, NSResponder))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
    struct Cover;

    unsafe impl NSObjectProtocol for Cover {}

    impl Cover {
        // A window without a title bar takes no keyboard unless it says so.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }

        /// The menu of an app that is not active is not asked for shortcuts, so they are met here.
        #[unsafe(method(performKeyEquivalent:))]
        fn perform_key_equivalent(&self, event: &NSEvent) -> bool {
            self.shortcut(event)
        }
    }
);

impl Cover {
    fn shortcut(&self, event: &NSEvent) -> bool {
        let held = event.modifierFlags();
        let others = NSEventModifierFlags::Control | NSEventModifierFlags::Option;
        if !held.contains(NSEventModifierFlags::Command) || held.intersects(others) {
            return false;
        }
        let shift = held.contains(NSEventModifierFlags::Shift);
        let edit = |action: Sel| {
            // SAFETY: the editing actions of AppKit take the sender, which may be nil.
            self.firstResponder().is_some_and(|r| unsafe { r.tryToPerform_with(action, None) })
        };
        match letter(event).as_str() {
            "z" if shift => hear(Input::Redo),
            "z" => hear(Input::Undo),
            // In a comment it copies letters, otherwise everything.
            "c" if self.writes() => return edit(sel!(copy:)),
            "c" => hear(Input::OnlyClipboard),
            "x" => return edit(sel!(cut:)),
            "v" => {
                // Words that are spoken arrive as a paste. Without a comment they begin one.
                if !self.writes() {
                    hear(Input::Letters(String::new()));
                }
                return edit(sel!(paste:));
            }
            "a" => return edit(sel!(selectAll:)),
            "q" => NSApplication::sharedApplication(self.mtm()).terminate(None),
            _ => return false,
        }
        true
    }

    fn writes(&self) -> bool {
        self.firstResponder().is_some_and(|first| first.downcast::<NSTextView>().is_ok())
    }
}

/// What the clear sheet over the picture shows.
#[derive(Default)]
struct Drawn {
    shapes: Vec<Shape>,
    hint: bool,
    tags: Vec<Tag>,
}

#[derive(Default)]
pub struct Ivars {
    image: RefCell<Option<Retained<CGImage>>>,
    drawn: RefCell<Drawn>,
    still: OnceCell<Retained<Still>>,
    dark: OnceCell<Retained<Dark>>,
    /// Its boxes: as many as were ever needed; those that are not needed now are hidden.
    shades: RefCell<Vec<Retained<Shade>>>,
    ring: OnceCell<Retained<NSView>>,
    ink: OnceCell<Retained<Ink>>,
    /// The comment that is open, and one that is closing into its number.
    note: OnceCell<Retained<NoteView>>,
    closing: OnceCell<Retained<Still>>,
    close: Ticker,
    button: OnceCell<Retained<ButtonView>>,
    names: OnceCell<Retained<NamesView>>,
    step: Ticker,
    /// The number of a new region grows into its size.
    number: Ticker,
    newest: Cell<usize>,
    /// Which number moves, and how it is now.
    pose: Cell<Option<(usize, Pose)>>,
    /// The comment that is open, by its place among all.
    open: Cell<Option<usize>>,
    /// What goes along, small under the button, and large while the mouse is held on it.
    small: OnceCell<Retained<Still>>,
    large: OnceCell<Retained<Still>>,
    crop: Cell<Rect>,
    /// None unless somebody watches.
    asked: RefCell<Option<Vec<NSRect>>>,
    /// Nothing may be drawn before the picture is there, or it would be in it.
    quiet: Cell<bool>,
    /// The owner is still learning the keys.
    learning: Cell<bool>,
}

define_class!(
    /// The whole screen: takes the mouse and the keys, and holds the sheets below in their order.
    // SAFETY: a view may be subclassed, and `Stage` has no `Drop`.
    #[unsafe(super(NSView, NSResponder))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct Stage;

    unsafe impl NSObjectProtocol for Stage {}

    impl Stage {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(resetCursorRects))]
        fn reset_cursor_rects(&self) {
            self.addCursorRect_cursor(self.bounds(), &NSCursor::crosshairCursor());
        }

        #[unsafe(method(cursorUpdate:))]
        fn cursor_update(&self, _event: &NSEvent) {
            NSCursor::crosshairCursor().set();
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            hear(Input::Press { at: self.at(event), near: NEAR });
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            hear(Input::Hover((!self.on_button(event)).then(|| self.at(event))));
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            hear(Input::Drag { at: self.at(event), free: is_free(event) });
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            hear(Input::Release { at: self.at(event), free: is_free(event) });
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            match event.keyCode() {
                ESC => hear(Input::Escape),
                RETURN | ENTER => hear(enter(Some(event))),
                TAB => {
                    let back = event.modifierFlags().contains(NSEventModifierFlags::Shift);
                    hear(Input::Else { back });
                }
                DOWN | UP => hear(Input::Else { back: event.keyCode() == UP }),
                BACKSPACE | DELETE => hear(Input::Backspace),
                _ => {
                    // The arrows and the like are letters of a private kind.
                    let letters = event.characters().map(|c| note::whole(&c)).unwrap_or_default();
                    let real = |c: char| !c.is_control() && !('\u{f700}'..='\u{f8ff}').contains(&c);
                    if !letters.trim().is_empty() && letters.chars().all(real) {
                        hear(Input::Letters(letters));
                    }
                }
            }
        }
    }

    unsafe impl NSWindowDelegate for Stage {
        #[unsafe(method(windowDidResignKey:))]
        fn window_did_resign_key(&self, _notification: &NSNotification) {
            hear(Input::LostKeyboard);
        }
    }

    unsafe impl NSControlTextEditingDelegate for Stage {
        #[unsafe(method(controlTextDidChange:))]
        fn text_did_change(&self, notification: &NSNotification) {
            let field = notification.object().and_then(|o| o.downcast::<NSTextField>().ok());
            if let Some(field) = field {
                self.note().keep_lines();
                hear(Input::Text(note::whole(&field.stringValue())));
            }
        }

        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn do_command(&self, _field: &NSControl, text: &NSTextView, command: Sel) -> bool {
            self.command(text, command)
        }
    }

    unsafe impl NSTextFieldDelegate for Stage {}
);

define_class!(
    /// A picture. Its layer holds it, which costs nothing.
    // SAFETY: a view may be subclassed, and `Still` has no `Drop`.
    #[unsafe(super(NSView, NSResponder))]
    #[thread_kind = MainThreadOnly]
    #[ivars = RefCell<Option<Retained<CGImage>>>]
    pub struct Still;
);

impl Still {
    pub fn new(place: NSRect, main: MainThreadMarker) -> Retained<Still> {
        let this = Still::alloc(main).set_ivars(RefCell::new(None));
        // SAFETY: NSView's own initialiser.
        let this: Retained<Still> = unsafe { msg_send![super(this), initWithFrame: place] };
        this.setLayerContentsRedrawPolicy(NSViewLayerContentsRedrawPolicy::Never);
        this.setHidden(true);
        this
    }

    /// Set first and shown then: it never stands there empty.
    pub fn show(&self, image: Option<Retained<CGImage>>) {
        if let Some(layer) = motion::layer(self) {
            // SAFETY: `contents` of a CALayer takes a CGImage as an object.
            unsafe {
                let image = image.as_ref().map(|image| &*(&raw const **image).cast::<AnyObject>());
                let _: () = msg_send![&layer, setContents: image];
            }
        }
        self.setHidden(image.is_none());
        *self.ivars().borrow_mut() = image;
    }
}

define_class!(
    /// What darkens the screen: one sheet, clear as a whole, that holds solid boxes. So no place can
    /// get darker than the sheet, whatever its boxes do.
    // SAFETY: a view may be subclassed, and `Dark` has no `Drop`.
    #[unsafe(super(NSView, NSResponder))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
    struct Dark;

    impl Dark {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

define_class!(
    /// A box of the dark sheet. Only its layer has a colour, and AppKit asks for it when the layer
    /// is there, which can be long after the box was made.
    // SAFETY: a view may be subclassed, and `Shade` has no `Drop`.
    #[unsafe(super(NSView, NSResponder))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
    struct Shade;

    impl Shade {
        #[unsafe(method(wantsUpdateLayer))]
        fn wants_update_layer(&self) -> bool {
            true
        }

        #[unsafe(method(updateLayer))]
        fn update_layer(&self) {
            set_background(self, &color(DARK).CGColor());
        }
    }
);

define_class!(
    /// The clear sheet with the regions on it. Only what changed is drawn again.
    // SAFETY: a view may be subclassed, and `Ink` has no `Drop`.
    #[unsafe(super(NSView, NSResponder))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
    struct Ink;

    impl Ink {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, dirty: NSRect) {
            if let Some(stage) = stage_of(self) {
                stage.draw_ink(dirty);
            }
        }
    }
);

fn stage_of(view: &NSView) -> Option<Retained<Stage>> {
    // SAFETY: only read, on the main thread.
    unsafe { view.superview() }.and_then(|view| view.downcast::<Stage>().ok())
}

const HINT: [crate::paint::Key; 2] =
    [("Click", "or drag over what you mean", true), ("Esc", "Leave", false)];

/// The mouse went down on the small picture, or up again.
pub fn show_large(view: &NSView, on: bool) {
    if let Some(stage) = stage_of(view) {
        stage.show_large(on);
    }
}

/// Where on the picture the mouse is, for what lies over it.
pub fn place_of(view: &NSView, event: &NSEvent) -> Point {
    stage_of(view).map(|stage| stage.at(event)).unwrap_or_default()
}

impl Stage {
    fn at(&self, event: &NSEvent) -> Point {
        let at = self.convertPoint_fromView(event.locationInWindow(), None);
        point(at.x as f32, at.y as f32)
    }

    pub fn note(&self) -> &NoteView {
        self.ivars().note.get().expect("made with the stage")
    }

    pub fn names(&self) -> &NamesView {
        self.ivars().names.get().expect("made with the stage")
    }

    fn button(&self) -> &ButtonView {
        self.ivars().button.get().expect("made with the stage")
    }

    fn command(&self, text: &NSTextView, command: Sel) -> bool {
        let event = NSApplication::sharedApplication(self.mtm()).currentEvent();
        let shift = event
            .as_ref()
            .is_some_and(|event| event.modifierFlags().contains(NSEventModifierFlags::Shift));
        let names = !self.names().isHidden();
        if command == sel!(insertNewline:) && shift && !names {
            // SAFETY: an action of AppKit, whose sender may be nil.
            unsafe { text.insertNewlineIgnoringFieldEditor(None) };
        } else if command == sel!(insertNewline:) {
            hear(enter(event.as_deref()));
        } else if command == sel!(cancelOperation:) {
            hear(Input::Escape);
        } else if command == sel!(insertTab:) {
            hear(Input::Else { back: false });
        } else if command == sel!(insertBacktab:) {
            hear(Input::Else { back: true });
        } else if names && command == sel!(moveDown:) {
            hear(Input::Else { back: false });
        } else if names && command == sel!(moveUp:) {
            hear(Input::Else { back: true });
        } else {
            return false;
        }
        true
    }

    fn on_button(&self, event: &NSEvent) -> bool {
        let on = |view: &NSView| {
            let at = view.convertPoint_fromView(event.locationInWindow(), None);
            !view.isHidden() && inside(view.bounds(), at)
        };
        on(self.button()) || on(self.names())
    }

    /// For the self-test: which parts of the sheet with the regions were to be painted anew since
    /// this was asked last.
    pub fn asked(&self) -> Vec<NSRect> {
        self.ivars().asked.replace(Some(Vec::new())).unwrap_or_default()
    }

    fn ink_changed(&self, r: NSRect) {
        if let Some(asked) = &mut *self.ivars().asked.borrow_mut() {
            asked.push(r);
        }
        if let Some(ink) = self.ivars().ink.get() {
            ink.setNeedsDisplayInRect(r);
        }
    }

    fn hint_place(&self) -> NSRect {
        let (size, wide) = (self.bounds().size, keys_wide(&HINT) + 32.0);
        area(((size.width - wide) / 2.0).round(), size.height - 120.0, wide, 52.0)
    }

    /// Show what the flow says now.
    fn paint(&self, view: &View) {
        let ivars = self.ivars();
        if ivars.quiet.get() {
            return;
        }
        let begun = view.regions.is_empty() && *view.state == State::Open;
        let hint = begun && ivars.learning.get();
        let as_many;
        let mut changed: Option<NSRect> = None;
        let mut note = |r: NSRect| changed = Some(changed.map_or(r, |all| both(all, r)));
        {
            let mut drawn = ivars.drawn.borrow_mut();
            let most = drawn.shapes.len().max(view.shapes.len());
            for i in 0..most {
                let (before, now) = (drawn.shapes.get(i), view.shapes.get(i));
                if before != now {
                    before.into_iter().chain(now).for_each(|shape| note(reach(shape)));
                }
            }
            // A number stands out over its region, so the reach of the outline is not enough.
            let most = drawn.tags.len().max(view.tags.len());
            for i in 0..most {
                let (before, now) = (drawn.tags.get(i), view.tags.get(i));
                if before != now {
                    before.into_iter().chain(now).for_each(|tag| note(paint::reach_of_tag(tag)));
                }
            }
            as_many = drawn.tags.len() == view.tags.len();
            if drawn.hint != hint {
                note(grown(self.hint_place(), 2.0));
            }
            drawn.shapes.clone_from(&view.shapes);
            drawn.hint = hint;
            drawn.tags.clone_from(&view.tags);
        }
        if let Some(changed) = changed {
            self.ink_changed(changed);
        }
        self.shade(&view.dimmed);
        self.show_note(view, as_many);
        self.names().show(view.button.as_ref(), self.bounds().size);
        self.move_button(view.button.as_ref());
    }

    /// The comment that opens springs out of its number, and one that was only shown flies back.
    /// `as_many`: there are as many regions as before.
    fn show_note(&self, view: &View, as_many: bool) {
        let (note, ivars) = (self.note(), self.ivars());
        let now = view.note.as_ref().map(|note| note.index);
        let before = ivars.open.replace(now);
        if now == before && !note.isHidden() {
            return note.show(view.note.as_ref());
        }
        let tag_of = |index: Option<usize>| {
            let tag = view.tags.iter().find(|tag| Some(tag.number) == index.map(|i| i + 1));
            tag.map(|tag| (tag.number, rect(tag.place)))
        };
        if let Some((_, place)) = tag_of(now) {
            // What still flies into this number has nothing to do there any more.
            ivars.close.stop();
            note.show(view.note.as_ref());
            return motion::open(note, middle(place));
        }
        // After one is taken away the numbers mean others.
        if as_many && let Some((number, place)) = tag_of(before) {
            self.fly(number, place);
        }
        note.show(None);
    }

    /// The button is at its new place at once, but for a moment it is seen on its way.
    fn move_button(&self, button: Option<&flow::Button>) {
        let view = self.button();
        let Some(button) = button else {
            self.show_large(false);
            return view.setHidden(true);
        };
        view.show(button);
        let (to, from) = (rect(button.place), view.frame());
        if from != to || view.isHidden() {
            let step = &self.ivars().step;
            step.stop();
            if view.isHidden() || motion::less() {
                view.setFrame(to);
            } else {
                let this = Weak::from_retained(&self.retain());
                step.start(flow::motion::STEP_TIME, move |t| {
                    let way = flow::motion::smooth(t, flow::motion::STEP_TIME);
                    if let Some(this) = this.load() {
                        this.button().setFrame(between(from, to, way));
                    }
                });
            }
            view.setHidden(false);
        }
        self.show_crop(button.crop);
    }

    /// The part of the picture that goes along, cut out of what lies under the layer.
    fn show_crop(&self, crop: Rect) {
        let ivars = self.ivars();
        let (Some(small), Some(large)) = (ivars.small.get(), ivars.large.get()) else { return };
        let fit = |into: NSRect| {
            let zoom = (into.size.width / f64::from(crop.width))
                .min(into.size.height / f64::from(crop.height));
            let (w, h) = (f64::from(crop.width) * zoom, f64::from(crop.height) * zoom);
            let x = into.origin.x + (into.size.width - w) / 2.0;
            area(x.round(), (into.origin.y + (into.size.height - h) / 2.0).round(), w, h)
        };
        small.setFrame(fit(self.button().picture_place()));
        let all = self.bounds().size;
        large.setFrame(fit(area(40.0, 40.0, all.width - 80.0, all.height - 80.0)));
        let there = ivars.crop.replace(crop) == crop && !small.isHidden();
        if there {
            return;
        }
        let image = ivars.image.borrow();
        let part = image.as_deref().and_then(|image| {
            let scale = CGImage::width(Some(image)) as f64 / all.width;
            let r = rect(crop);
            let px = area(
                r.origin.x * scale,
                r.origin.y * scale,
                r.size.width * scale,
                r.size.height * scale,
            );
            CGImage::with_image_in_rect(Some(image), px)
        });
        small.show(part.map(Into::into));
    }

    fn show_large(&self, on: bool) {
        let ivars = self.ivars();
        if let (Some(small), Some(large)) = (ivars.small.get(), ivars.large.get()) {
            large.show(if on { small.ivars().borrow().clone() } else { None });
        }
    }

    /// Everything that still moves jumps into its place, but for a comment that flies.
    fn stop(&self) {
        let ivars = self.ivars();
        ivars.number.stop();
        ivars.step.stop();
        motion::stop(self.note());
        ivars.dark.get().into_iter().for_each(|dark| motion::stop(dark));
        ivars.ring.get().into_iter().for_each(|ring| motion::stop(ring));
    }

    fn shade(&self, dimmed: &[Rect]) {
        let ivars = self.ivars();
        let Some(dark) = ivars.dark.get() else { return };
        let mut shades = ivars.shades.borrow_mut();
        while shades.len() < dimmed.len() {
            let shade = shade(self.mtm());
            dark.addSubview(&shade);
            shades.push(shade);
        }
        for (i, shade) in shades.iter().enumerate() {
            if let Some(r) = dimmed.get(i) {
                shade.setFrame(rect(*r));
            }
            shade.setHidden(i >= dimmed.len());
        }
        let before = dark.isHidden();
        dark.setHidden(dimmed.is_empty());
        if before && !dimmed.is_empty() {
            motion::dim(dark);
        }
    }

    /// A region has come to rest here.
    fn land(&self, r: NSRect) {
        if let Some(ring) = self.ivars().ring.get()
            && !self.ivars().quiet.get()
        {
            // The frame of the active region lies around it, 4 points wide.
            ring.setFrame(grown(r, 4.0));
            motion::land(ring);
            if !motion::less() {
                let this = Weak::from_retained(&self.retain());
                // The newest region has the highest number.
                let newest = self.ivars().newest.get();
                self.ivars().number.start(flow::motion::NUMBER_TIME, move |t| {
                    if let Some(this) = this.load() {
                        this.size_number(newest, flow::motion::number(t));
                    }
                });
            }
        }
    }

    /// It grows out of its corner; 1 is its size at rest.
    pub fn size_number(&self, number: usize, size: f64) {
        self.pose_number(number, Pose { size: (size, size), ..Pose::REST });
    }

    fn pose_number(&self, number: usize, pose: Pose) {
        self.ivars().pose.set((pose != Pose::REST).then_some((number, pose)));
        let drawn = self.ivars().drawn.borrow();
        let place = drawn.tags.iter().find(|tag| tag.number == number).map(paint::swing_of_tag);
        drop(drawn);
        place.into_iter().for_each(|place| self.ink_changed(place));
    }

    /// The comment that was written flies into its number.
    fn close_note(&self, view: &View) {
        let number = self.ivars().open.take().map(|index| index + 1);
        if let Some(tag) = view.tags.iter().find(|tag| Some(tag.number) == number) {
            self.fly(tag.number, rect(tag.place));
        }
    }

    /// The open comment flies into its number, which takes the blow. Only a picture of it does: the
    /// comment itself is closed already, and nothing waits.
    fn fly(&self, number: usize, to: NSRect) {
        let (note, ivars) = (self.note(), self.ivars());
        let Some(closing) = ivars.closing.get() else { return };
        if note.isHidden() || motion::less() {
            return;
        }
        let from = note.frame();
        ivars.close.stop();
        closing.show(paint::picture_of(note));
        let this = Weak::from_retained(&self.retain());
        ivars.close.start(flow::motion::CLOSE_TIME, move |t| {
            if let Some(this) = this.load() {
                this.fly_at(from, to, number, t);
            }
        });
    }

    /// Just as it is `t` seconds after it began.
    pub fn fly_at(&self, from: NSRect, to: NSRect, number: usize, t: f64) {
        use flow::motion::{ACROSS, ALONG, FLY_TIME, PUSH, flight, swing};
        let Some(closing) = self.ivars().closing.get() else { return };
        let (start, end) = (middle(from), middle(to));
        let (x, y) = (end.x - start.x, end.y - start.y);
        let far = x.hypot(y).max(1.0);
        // Which part of the way goes sideways, and which up or down.
        let (x, y) = (x / far, y / far);
        if t < FLY_TIME {
            let now = flight(t);
            let side = |from: f64, to: f64, along: f64| {
                (from + (to - from) * now.small) * (1.0 + now.long * along.abs())
            };
            let wide = side(from.size.width, to.size.width, x);
            let high = side(from.size.height, to.size.height, y);
            let way = now.way * far;
            let (left, top) = (start.x + x * way - wide / 2.0, start.y + y * way - high / 2.0);
            closing.setFrame(area(left, top, wide, high));
        } else if !closing.isHidden() {
            closing.show(None);
        }
        let out = swing(t);
        let size = |along: f64| 1.0 + out * (ACROSS + (ALONG - ACROSS) * along.abs());
        let (wide, high) = (size(x), size(y));
        let shift =
            |along: f64, side: f64, size: f64| along * PUSH * out + side * (1.0 - size) / 2.0;
        let shift = (shift(x, to.size.width, wide), shift(y, to.size.height, high));
        self.pose_number(number, Pose { size: (wide, high), shift });
    }

    pub fn draw_ink(&self, dirty: NSRect) {
        let drawn = self.ivars().drawn.borrow();
        for s in drawn.shapes.iter().filter(|s| meet(reach(s), dirty)) {
            shape(s);
        }
        let moving = self.ivars().pose.get();
        for tag in drawn.tags.iter().filter(|tag| meet(paint::swing_of_tag(tag), dirty)) {
            let pose = moving.filter(|(number, _)| *number == tag.number);
            paint::tag(tag, pose.map_or(Pose::REST, |(_, pose)| pose));
        }
        if drawn.hint {
            let place = self.hint_place();
            plate(place, 12.0, look::CARD, look::LINE);
            keys(&HINT, place.origin.x + 16.0, place.origin.y + place.size.height / 2.0);
        }
    }
}

pub fn middle(r: NSRect) -> NSPoint {
    NSPoint::new(r.origin.x + r.size.width / 2.0, r.origin.y + r.size.height / 2.0)
}

/// Part of the way from one place to another.
fn between(from: NSRect, to: NSRect, way: f64) -> NSRect {
    let mix = |a: f64, b: f64| a + (b - a) * way;
    area(
        mix(from.origin.x, to.origin.x),
        mix(from.origin.y, to.origin.y),
        mix(from.size.width, to.size.width).max(1.0),
        mix(from.size.height, to.size.height).max(1.0),
    )
}

/// The number macOS gives a screen, or 0. NSScreen has a method for it only from macOS 26 on.
fn number_of(screen: &NSScreen) -> u32 {
    let number = screen.deviceDescription().objectForKey(&NSString::from_str("NSScreenNumber"));
    let number = number.and_then(|number| number.downcast::<NSNumber>().ok());
    number.map_or(0, |number| number.as_i64() as u32)
}

/// The layer of one screen, ready to be shown.
pub struct Layer {
    window: Retained<Cover>,
    pub stage: Retained<Stage>,
    /// The number macOS gives the screen.
    pub display: u32,
    pub frame: Frame,
    /// So far down does the menu bar go, or would, where it hides by itself.
    pub bar: f32,
}

/// One that hides by itself says nothing of its height, and may be open when the key is pressed. None
/// is higher than this, but for the one beside a notch.
const HIDDEN_BAR: f64 = 31.0;
/// And none is lower than this.
const LOWEST_BAR: f64 = 20.0;

fn bar_of(screen: &NSScreen) -> f32 {
    let top = |place: NSRect| place.origin.y + place.size.height;
    let there = (top(screen.frame()) - top(screen.visibleFrame())).max(screen.safeAreaInsets().top);
    (if there >= LOWEST_BAR { there } else { HIDDEN_BAR }) as f32
}

impl Layer {
    pub fn over(screen: &NSScreen, main: MainThreadMarker) -> Layer {
        let layer = Layer::new(screen.frame(), screen.backingScaleFactor(), main);
        Layer { display: number_of(screen), bar: bar_of(screen), ..layer }
    }

    /// `place` is in the coordinates of the screens. The window is not shown.
    pub fn new(place: NSRect, scale: f64, main: MainThreadMarker) -> Layer {
        let cover = Cover::alloc(main).set_ivars(());
        // SAFETY: NSPanel's own initialiser.
        let window: Retained<Cover> = unsafe {
            msg_send![
                super(cover),
                initWithContentRect: place,
                styleMask: NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
                backing: NSBackingStoreType::Buffered,
                defer: false,
            ]
        };
        // SAFETY: held by a `Retained`, so closing must not let go of it once more.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setLevel(LEVEL);
        window.setOpaque(false);
        // All but nothing: over a wholly clear place macOS gives the mouse to the window below.
        window.setBackgroundColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(
            0.0, 0.0, 0.0, 0.004,
        )));
        window.setHasShadow(false);
        window.setHidesOnDeactivate(false);
        window.setAnimationBehavior(NSWindowAnimationBehavior::None);
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        // Said outright, it also holds for the clear places.
        window.setIgnoresMouseEvents(false);
        // SAFETY: a constant string of the system.
        let dark = unsafe { NSAppearanceNameDarkAqua };
        window.setAppearance(NSAppearance::appearanceNamed(dark).as_deref());

        let stage = stage(place.size, main);
        window.setContentView(Some(&stage));
        window.setDelegate(Some(ProtocolObject::from_ref(&*stage)));
        window.makeFirstResponder(Some(&stage));
        let px = |side: f64| (side * scale).round() as u32;
        let frame = Frame {
            width_px: px(place.size.width),
            height_px: px(place.size.height),
            scale: scale as f32,
        };
        Layer { window, stage, display: 0, frame, bar: 0.0 }
    }

    /// Draw everything once, so that the first time is not the slow one.
    pub fn warm(&self) {
        look::sign(NSRect::ZERO, look::HEAD);
        self.window.displayIfNeeded();
    }

    /// Clean for a new picture. `quiet`: draw nothing until it is there. `learning`: name the keys.
    pub fn clear(&self, quiet: bool, learning: bool) {
        let stage = &self.stage;
        self.picture(None);
        self.close_edit();
        stage.ivars().close.stop();
        stage.ivars().open.set(None);
        stage.note().show(None);
        stage.names().setHidden(true);
        stage.button().setHidden(true);
        *stage.ivars().drawn.borrow_mut() = Drawn::default();
        stage.ink_changed(stage.bounds());
        stage.shade(&[]);
        stage.show_large(false);
        stage.ivars().quiet.set(quiet);
        stage.ivars().learning.set(learning);
    }

    pub fn raise(&self) {
        cursor_from_behind();
        self.window.orderFrontRegardless();
        self.window.makeKeyWindow();
        NSCursor::crosshairCursor().set();
        self.window.displayIfNeeded();
    }

    pub fn lower(&self) {
        self.window.orderOut(None);
    }

    /// Any new input ends every movement at once: what still moves jumps into its place.
    pub fn stop_for(&self, input: &Input) {
        let by_itself = matches!(
            input,
            Input::Hover(_)
                | Input::Looked(_)
                | Input::Picture { .. }
                | Input::People { .. }
                | Input::Copied { .. }
                | Input::Sent { .. }
                | Input::Opened { .. }
                | Input::AskedEnough(_)
                | Input::Edges { .. }
                | Input::Forget(_)
        );
        // The second half of the click that closes a comment does not end its flight.
        let of_a_click = matches!(input, Input::Drag { .. } | Input::Release { .. });
        if !by_itself {
            self.stage.stop();
            if !of_a_click {
                self.stage.ivars().close.stop();
            }
        }
    }

    /// Lay the picture under everything; from then on the screen stands still.
    pub fn picture(&self, image: Option<&Image>) {
        let ivars = self.stage.ivars();
        let image: Option<Retained<CGImage>> = image.map(|image| image.0.clone().into());
        if let Some(still) = ivars.still.get() {
            still.show(image.clone());
        }
        if let Some(small) = ivars.small.get() {
            small.show(None);
        }
        *ivars.image.borrow_mut() = image;
        ivars.quiet.set(false);
    }

    /// Do what is for the layer to do.
    pub fn act(&self, act: &Do, view: &View) {
        let stage = &self.stage;
        match act {
            Do::Redraw => stage.paint(view),
            Do::Landed(region) => {
                stage.ivars().newest.set(view.regions.len());
                stage.land(rect(*region));
            }
            Do::Edit { text, .. } => {
                // The sheet first, so that the field has its place on it.
                stage.paint(view);
                let note = stage.note();
                if note.is_composing() {
                    return;
                }
                note.set_field(text);
                if note.field().currentEditor().is_none() {
                    self.window.makeFirstResponder(Some(note.field()));
                }
                note.begin_writing();
            }
            Do::CloseEdit => {
                stage.close_note(view);
                self.close_edit();
            }
            Do::Find => {
                stage.paint(view);
                let finder = stage.names().finder();
                finder.setStringValue(&NSString::new());
                self.window.makeFirstResponder(Some(finder));
            }
            Do::CloseFind => {
                self.window.makeFirstResponder(Some(stage));
                stage.names().setHidden(true);
            }
            // The app's part, and nothing on the layer changes with it.
            Do::Look
            | Do::Catch(_)
            | Do::Show
            | Do::Hold(_)
            | Do::AskWho
            | Do::ShowLast(_)
            | Do::Finish { .. }
            | Do::Send { .. }
            | Do::Told(_)
            | Do::NotTold(..)
            | Do::AskFor { .. }
            | Do::NotRead(..)
            | Do::Leave { .. }
            | Do::LetGo
            | Do::Say(_) => {}
        }
    }

    fn close_edit(&self) {
        let stage = &self.stage;
        self.window.makeFirstResponder(Some(stage));
        stage.note().show(None);
    }

    /// The part that goes along, and where it is in the coordinates of the screens.
    pub fn part(&self) -> (Option<Retained<CGImage>>, NSRect) {
        let ivars = self.stage.ivars();
        let picture = ivars.small.get().and_then(|small| small.ivars().borrow().clone());
        let (crop, all) = (rect(ivars.crop.get()), self.window.frame());
        // The layer counts from the top, the screens from the bottom.
        let up = all.size.height - crop.origin.y - crop.size.height;
        let place = area(
            all.origin.x + crop.origin.x,
            all.origin.y + up,
            crop.size.width,
            crop.size.height,
        );
        (picture, place)
    }

    /// The way back: a place in the coordinates of the screens, on whole pixels of the layer.
    pub fn found(&self, place: NSRect) -> Rect {
        let (all, scale) = (self.window.frame(), f64::from(self.frame.scale));
        let snap = |v: f64| ((v * scale).round() / scale) as f32;
        let (top, height) = (all.origin.y + all.size.height, place.size.height);
        Rect {
            x: snap(place.origin.x - all.origin.x),
            y: snap(top - place.origin.y - height),
            width: snap(place.size.width),
            height: snap(height),
        }
    }

    /// Whether this place, in the coordinates of the screens, is on the screen of this layer.
    pub fn holds(&self, at: NSPoint) -> bool {
        let f = self.window.frame();
        (f.origin.x..=f.origin.x + f.size.width).contains(&at.x)
            && (f.origin.y..=f.origin.y + f.size.height).contains(&at.y)
    }

    pub fn window(&self) -> &NSWindow {
        &self.window
    }
}

fn shade(main: MainThreadMarker) -> Retained<Shade> {
    let shade = Shade::alloc(main).set_ivars(());
    // SAFETY: NSView's own initialiser.
    let shade: Retained<Shade> = unsafe { msg_send![super(shade), initWithFrame: NSRect::ZERO] };
    shade.setHidden(true);
    shade
}

/// For the self-test: one more box on the dark sheet, over all others.
pub fn lay_over(stage: &Stage) -> Option<Retained<NSView>> {
    let dark = stage.ivars().dark.get()?;
    let shade = shade(stage.mtm());
    dark.addSubview(&shade);
    shade.setFrame(dark.bounds());
    shade.setHidden(false);
    Some(shade.into_super())
}

/// All sheets of the layer, from the lowest to the highest: the picture, the dark sheet, the ring that
/// settles, the regions with their numbers, a comment that closes, the button, the names, the comment
/// that is open, and the large picture while the mouse is held.
fn stage(size: NSSize, main: MainThreadMarker) -> Retained<Stage> {
    let whole = area(0.0, 0.0, size.width, size.height);
    let stage = Stage::alloc(main).set_ivars(Ivars::default());
    let ink = Ink::alloc(main).set_ivars(());
    // SAFETY: NSView's own initialiser, twice.
    let (stage, ink): (Retained<Stage>, Retained<Ink>) = unsafe {
        (msg_send![super(stage), initWithFrame: whole], msg_send![super(ink), initWithFrame: whole])
    };
    stage.setWantsLayer(true);
    let still = Still::new(whole, main);
    let dark = Dark::alloc(main).set_ivars(());
    // SAFETY: NSView's own initialiser.
    let dark: Retained<Dark> = unsafe { msg_send![super(dark), initWithFrame: whole] };
    dark.setWantsLayer(true);
    dark.setAlphaValue(flow::motion::DIM);
    dark.setHidden(true);
    let ring = NSView::initWithFrame(NSView::alloc(main), NSRect::ZERO);
    let (note, closing) = (NoteView::new(main), Still::new(NSRect::ZERO, main));
    let (button, names) = (ButtonView::new(main), NamesView::new(main));
    let (small, large) = (Still::new(NSRect::ZERO, main), Still::new(NSRect::ZERO, main));
    ink.setClipsToBounds(true);
    stage.addSubview(&still);
    stage.addSubview(&dark);
    stage.addSubview(&ring);
    stage.addSubview(&ink);
    stage.addSubview(&closing);
    stage.addSubview(&button);
    stage.addSubview(&names);
    stage.addSubview(&note);
    stage.addSubview(&large);
    button.addSubview(&small);
    set_ring(&ring);
    // SAFETY: the stage holds the fields, and both let go of a delegate that is gone.
    unsafe {
        note.field().setDelegate(Some(ProtocolObject::from_ref(&*stage)));
        names.finder().setDelegate(Some(ProtocolObject::from_ref(&*stage)));
    };

    // SAFETY: the stage owns the tracking area, whose owner it is.
    let tracking = unsafe {
        NSTrackingArea::initWithRect_options_owner_userInfo(
            <NSTrackingArea as objc2::AnyThread>::alloc(),
            whole,
            NSTrackingAreaOptions::CursorUpdate
                | NSTrackingAreaOptions::MouseMoved
                | NSTrackingAreaOptions::ActiveAlways
                | NSTrackingAreaOptions::InVisibleRect,
            Some(&stage),
            None,
        )
    };
    stage.addTrackingArea(&tracking);
    let ivars = stage.ivars();
    let _ = ivars.still.set(still);
    let _ = ivars.dark.set(dark);
    let _ = ivars.ring.set(ring);
    let _ = ivars.ink.set(ink);
    let _ = ivars.note.set(note);
    let _ = ivars.closing.set(closing);
    let _ = ivars.button.set(button);
    let _ = ivars.names.set(names);
    let _ = ivars.small.set(small);
    let _ = ivars.large.set(large);
    stage
}

fn set_background(view: &NSView, color: &CGColor) {
    if let Some(layer) = motion::layer(view) {
        // SAFETY: `backgroundColor` of a CALayer takes a CGColor.
        let _: () = unsafe { msg_send![&layer, setBackgroundColor: color] };
    }
}

/// The ring that settles on a new region; it is only ever seen while it moves.
fn set_ring(view: &NSView) {
    if let Some(layer) = motion::layer(view) {
        let accent = color(look::ACCENT).CGColor();
        // SAFETY: these are the plain properties of a CALayer.
        unsafe {
            let _: () = msg_send![&layer, setBorderColor: &*accent];
            let _: () = msg_send![&layer, setBorderWidth: 4.0_f64];
            let _: () = msg_send![&layer, setCornerRadius: 8.0_f64];
            let _: () = msg_send![&layer, setOpacity: 0.0_f32];
        }
    }
}

/// macOS lets only the active app choose the pointer, and the layer does not make this app active.
/// The switch for that has no public name, so it is looked for, and without it the pointer stays
/// an arrow.
fn cursor_from_behind() {
    type Connection = unsafe extern "C" fn() -> i32;
    type SetProperty = unsafe extern "C" fn(i32, i32, *const c_void, *const c_void) -> i32;
    unsafe extern "C" {
        fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
        static kCFBooleanTrue: *const c_void;
    }
    const ANYWHERE: *mut c_void = -2_isize as *mut c_void;
    thread_local!(static DONE: Cell<bool> = const { Cell::new(false) });
    if DONE.replace(true) {
        return;
    }
    // SAFETY: both functions have had these types since Mac OS X 10.5; a missing one is null.
    unsafe {
        let connection = dlsym(ANYWHERE, c"CGSMainConnectionID".as_ptr());
        let set = dlsym(ANYWHERE, c"CGSSetConnectionProperty".as_ptr());
        if connection.is_null() || set.is_null() {
            return;
        }
        let connection = std::mem::transmute::<*mut c_void, Connection>(connection)();
        let name = NSString::from_str("SetsCursorInBackground");
        std::mem::transmute::<*mut c_void, SetProperty>(set)(
            connection,
            connection,
            (&raw const *name).cast(),
            kCFBooleanTrue,
        );
    }
}
