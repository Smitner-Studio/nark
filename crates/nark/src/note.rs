//! The one comment that is open: a dark sheet beside its region with the words, or with the field
//! they are written in. Closed, it shrinks into its number.

use crate::look::{self, Face, color, font};
use crate::paint::{area, plate};
use flow::place::{FIELD, Field};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol};
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSEvent, NSResponder, NSStringDrawingOptions, NSStringNSExtendedStringDrawing, NSTextField,
    NSTextInputClient, NSTextView, NSView,
};
use objc2_foundation::{
    NSAttributedString, NSAttributedStringKey, NSDictionary, NSPoint, NSRange, NSRect, NSSize,
    NSString,
};
use std::cell::{OnceCell, RefCell};
use std::ptr::NonNull;

const WIDE: f64 = FIELD as f64;
const LETTERS: f64 = 17.0;
const LINE: f64 = 25.0;
const SIDE: f64 = 16.0;
const ABOVE: f64 = 11.0;
const BELOW: f64 = 12.0;
const CORNER: f64 = 8.0;
const HINT: &str = "What about it? You can leave this empty";
/// What stands there while the pointer is on a region without words.
const NOTHING: &str = "Click to write";

#[derive(Clone, Default, PartialEq)]
struct Shown {
    text: String,
    written: bool,
}

#[derive(Default)]
pub struct Ivars {
    shown: RefCell<Shown>,
    field: OnceCell<Retained<NSTextField>>,
}

define_class!(
    /// The mouse goes through it, except into the field.
    // SAFETY: a view may be subclassed, and `NoteView` has no `Drop`.
    #[unsafe(super(NSView, NSResponder))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct NoteView;

    unsafe impl NSObjectProtocol for NoteView {}

    impl NoteView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method_id(hitTest:))]
        fn hit_test(&self, at: NSPoint) -> Option<Retained<NSView>> {
            // SAFETY: NSView's own answer.
            let hit: Option<Retained<NSView>> = unsafe { msg_send![super(self), hitTest: at] };
            hit.filter(|_| self.ivars().shown.borrow().written)
        }

        /// A click beside the words is still a click on the comment.
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _event: &NSEvent) {}

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            plate(self.bounds(), CORNER, look::PAGE, look::EDGE);
            let shown = self.ivars().shown.borrow();
            if shown.written {
                // The field shows it.
                return;
            }
            let (text, ink) = match shown.text.as_str() {
                "" => (NOTHING, look::MUTED),
                text => (text, look::HEAD),
            };
            let high = self.bounds().size.height - ABOVE - BELOW;
            let how = NSStringDrawingOptions::UsesLineFragmentOrigin
                | NSStringDrawingOptions::TruncatesLastVisibleLine;
            let place = area(SIDE, ABOVE + in_line(), WIDE - 2.0 * SIDE, high);
            // SAFETY: the letters are a font, a colour and a paragraph style under their own names.
            unsafe {
                NSString::from_str(text).drawWithRect_options_attributes_context(
                    place,
                    how,
                    Some(&letters(ink)),
                    None,
                );
            }
        }
    }
);

fn letters(ink: u32) -> Retained<NSDictionary<NSAttributedStringKey, AnyObject>> {
    look::lines(&font(LETTERS, Face::Plain), ink, LINE)
}

/// Half of what is left of a line beside its letters: so they stand in its middle.
fn in_line() -> f64 {
    ((LINE - look::line_high(&font(LETTERS, Face::Plain))) / 2.0).round()
}

/// How high `text` is when it is broken into lines of this width.
fn high(text: &str) -> f64 {
    let text = NSString::from_str(if text.is_empty() { " " } else { text });
    // SAFETY: the letters are a font, a colour and a paragraph style under their own names.
    let r = unsafe {
        text.boundingRectWithSize_options_attributes_context(
            NSSize::new(WIDE - 2.0 * SIDE, 100_000.0),
            NSStringDrawingOptions::UsesLineFragmentOrigin,
            Some(&letters(look::HEAD)),
            None,
        )
    };
    (r.size.height / LINE).ceil().max(1.0) * LINE
}

impl NoteView {
    pub fn new(main: MainThreadMarker) -> Retained<NoteView> {
        let this = NoteView::alloc(main).set_ivars(Ivars::default());
        // SAFETY: NSView's own initialiser.
        let this: Retained<NoteView> =
            unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        let field = NSTextField::wrappingLabelWithString(&NSString::new(), main);
        field.setEditable(true);
        field.setSelectable(true);
        field.setFont(Some(&font(LETTERS, Face::Plain)));
        field.setTextColor(Some(&color(look::HEAD)));
        field.setPlaceholderAttributedString(Some(&look::hint(HINT, LETTERS)));
        field.setFocusRingType(objc2_app_kit::NSFocusRingType::None);
        this.setClipsToBounds(true);
        this.addSubview(&field);
        let _ = this.ivars().field.set(field);
        this.setHidden(true);
        this
    }

    pub fn field(&self) -> &NSTextField {
        self.ivars().field.get().expect("made in new")
    }

    pub fn show(&self, note: Option<&flow::Note>) {
        let Some(note) = note else { return self.setHidden(true) };
        let shown = Shown { text: note.text.to_owned(), written: note.written };
        let all = high(&shown.text);
        let place = place(&note.place, all);
        if !self.isHidden() && self.frame() == place && *self.ivars().shown.borrow() == shown {
            return;
        }
        let field = self.field();
        field.setHidden(!note.written);
        // The field sets its letters two points inside its edge. If not all lines fit, its end is
        // seen, where the cursor is.
        let top = (place.size.height - BELOW - all).min(ABOVE);
        field.setFrame(area(SIDE - 2.0, top + in_line(), WIDE - 2.0 * SIDE + 4.0, all));
        *self.ivars().shown.borrow_mut() = shown;
        self.setFrame(place);
        self.setNeedsDisplay(true);
        self.setHidden(false);
    }

    pub fn set_field(&self, text: &str) {
        // SAFETY: the letters are a font, a colour and a paragraph style under their own names.
        let text = unsafe {
            NSAttributedString::initWithString_attributes(
                NSAttributedString::alloc(),
                &NSString::from_str(text),
                Some(&letters(look::HEAD)),
            )
        };
        self.field().setAttributedStringValue(&text);
    }

    /// The keyboard is in the field now: what is typed gets the same lines as what is there, and
    /// the cursor stands behind it.
    pub fn begin_writing(&self) {
        let Some(editor) = self.editor() else { return };
        self.keep_lines();
        editor.setInsertionPointColor(Some(&color(look::ACCENT)));
        editor.setSelectedRange(NSRange::new(editor.string().length(), 0));
    }

    fn editor(&self) -> Option<Retained<NSTextView>> {
        self.field().currentEditor()?.downcast().ok()
    }

    /// An accent waits for its letter. Until both are there, the text is not ours to touch.
    pub fn is_composing(&self) -> bool {
        self.editor().is_some_and(|editor| editor.hasMarkedText())
    }

    /// A field for plain text forgets how high its lines are. Told again after every change, it does
    /// not jump when the comment ends.
    pub fn keep_lines(&self) {
        let Some(editor) = self.editor().filter(|_| !self.is_composing()) else { return };
        let letters = letters(look::HEAD);
        let all = NSRange::new(0, editor.string().length());
        // SAFETY: as in `set_field`, and `all` is the whole text.
        unsafe {
            if let Some(storage) = editor.textStorage() {
                storage.setAttributes_range(Some(&letters), all);
            }
            editor.setTypingAttributes(&letters);
        }
    }
}

/// `text` as a whole one. Some programs cut theirs off in the middle of an emoji, and `to_string` would
/// end the app at half a letter.
pub fn whole(text: &NSString) -> String {
    let mut letters = vec![0_u16; text.length()];
    let all = NSRange::new(0, letters.len());
    // SAFETY: there is room for all of them.
    unsafe { text.getCharacters_range(NonNull::from(&mut letters[..]).cast(), all) };
    String::from_utf16_lossy(&letters)
}

fn place(field: &Field, text: f64) -> NSRect {
    let high = (text + ABOVE + BELOW).min(f64::from(field.most)).max(LINE + ABOVE + BELOW);
    let edge = f64::from(field.edge);
    area(f64::from(field.left), if field.up { edge - high } else { edge }, WIDE, high)
}
