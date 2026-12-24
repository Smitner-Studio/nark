//! The button at the lower right, always the next step, and the line under it that says what goes
//! along. The names of all who could be told open over it.

use crate::grip::Grip;
use crate::layer::{hear, is_free, place_of, show_large};
use crate::look::{self, Face, color, font};
use crate::paint::{area, cut, flat, grown, inside, plate, rect, round, wide, write};
use flow::place::{BUTTON_HIGH, LINE_HIGH};
use flow::{Input, Next};
use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSBezierPath, NSEvent, NSGraphicsContext, NSResponder, NSTextField, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::cell::{Cell, OnceCell, RefCell};
use std::time::Instant;

const HIGH: f64 = BUTTON_HIGH as f64;
const LINE: f64 = LINE_HIGH as f64;
const CORNER: f64 = 9.0;
/// One name in the list, and the field above them.
const NAME: f64 = 34.0;
const FIND: f64 = 48.0;
const BELOW_NAMES: f64 = 8.0;
/// Between the names and the button, and to the edge of the screen.
const APART: f64 = 8.0;
const MOST_NAMES: usize = 12;

struct Name {
    /// Its place among all rows, as a click names it.
    index: usize,
    shown: String,
    picked: bool,
    open: bool,
}

struct Shown {
    next: Next,
    program: Option<String>,
    can_choose: bool,
}

#[derive(Default)]
pub struct Ivars {
    shown: RefCell<Option<Shown>>,
    leave_out: Cell<NSRect>,
    other: Cell<NSRect>,
    grip: Grip,
}

define_class!(
    // SAFETY: a view may be subclassed, and `ButtonView` has no `Drop`.
    #[unsafe(super(NSView, NSResponder))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct ButtonView;

    unsafe impl NSObjectProtocol for ButtonView {}

    impl ButtonView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            if inside(self.picture_place(), self.at(event)) {
                return show_large(self, true);
            }
            self.ivars().grip.down(place_of(self, event));
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            self.ivars().grip.dragged(place_of(self, event), is_free(event));
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            show_large(self, false);
            if self.ivars().grip.up(place_of(self, event), is_free(event)) {
                self.click(self.at(event));
            }
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            self.draw();
        }
    }
);

impl ButtonView {
    pub fn new(main: MainThreadMarker) -> Retained<ButtonView> {
        let this = ButtonView::alloc(main).set_ivars(Ivars::default());
        // SAFETY: NSView's own initialiser.
        let this: Retained<ButtonView> =
            unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        this.setHidden(true);
        this
    }

    fn at(&self, event: &NSEvent) -> NSPoint {
        self.convertPoint_fromView(event.locationInWindow(), None)
    }

    /// Take in what the flow says now. Its place is for whoever moves it.
    pub fn show(&self, button: &flow::Button) {
        *self.ivars().shown.borrow_mut() = Some(Shown {
            next: button.next.clone(),
            program: button.program.map(str::to_owned),
            can_choose: button.can_choose && matches!(button.next, Next::Go(_)),
        });
        self.setNeedsDisplay(true);
    }

    fn click(&self, at: NSPoint) {
        hear(if inside(self.ivars().leave_out.get(), at) {
            Input::ForgetProgram
        } else if inside(self.ivars().other.get(), at) {
            Input::Else { back: false }
        } else if at.y < HIGH {
            Input::Enter { held: false, at: Instant::now() }
        } else {
            return;
        });
    }

    /// Where the small picture of what goes along is.
    pub fn picture_place(&self) -> NSRect {
        area(8.0, HIGH + 4.0, 38.0, LINE - 8.0)
    }

    fn draw(&self) {
        let shown = self.ivars().shown.borrow();
        let Some(shown) = &*shown else { return };
        let size = self.bounds().size;
        plate(self.bounds(), CORNER, look::PAGE, look::EDGE);
        self.draw_next(shown, area(0.0, 0.0, size.width, HIGH));

        let small = font(13.0, Face::Plain);
        let middle = HIGH + LINE / 2.0;
        let picture = self.picture_place();
        plate(grown(picture, 1.0), 2.0, look::CARD, look::LINE);
        let left = picture.origin.x + picture.size.width + 9.0;
        let Some(program) = &shown.program else {
            self.ivars().leave_out.set(NSRect::ZERO);
            return write("This part goes along", left, middle, &small, look::LABEL);
        };
        const OUT: &str = "Hide the name";
        let button = wide(OUT, &small) + 14.0;
        let act = area(size.width - 8.0 - button, middle - 11.0, button, 22.0);
        let words = format!("With the name {program}");
        write(&cut(&words, act.origin.x - left - 8.0, &small), left, middle, &small, look::LABEL);
        plate(act, 5.0, look::PAGE, look::EDGE);
        write(OUT, act.origin.x + 7.0, middle, &small, look::BODY);
        self.ivars().leave_out.set(act);
    }

    fn draw_next(&self, shown: &Shown, go: NSRect) {
        let (words, filled, key) = match &shown.next {
            Next::Go(words) => (words, true, true),
            Next::First(words) => (words, false, true),
            Next::Wait(words) => (words, false, false),
        };
        if filled {
            plate(go, CORNER, look::ACCENT, look::ACCENT);
        } else if key {
            let path = round(grown(go, -0.75), CORNER - 0.75);
            path.setLineWidth(1.5);
            color(look::ACCENT).setStroke();
            path.stroke();
        }
        let middle = go.origin.y + go.size.height / 2.0;
        let ink = if filled { look::PAGE } else { look::HEAD };
        look::sign(area(14.0, middle - 14.0, 28.0, 28.0), ink);
        let mut right = go.size.width - 10.0;
        let strong = font(15.0, Face::Strong);
        if key {
            let cap = wide("Enter", &strong) + 24.0;
            right -= cap;
            let (inside, ink) =
                if filled { (look::PAGE, look::ACCENT) } else { (look::ACCENT, look::PAGE) };
            plate(area(right, middle - 18.0, cap, 36.0), 5.0, inside, inside);
            write("Enter", right + 12.0, middle, &strong, ink);
        }
        // The key for somebody else is there only while Enter would tell.
        let mut other = NSRect::ZERO;
        if shown.can_choose {
            let cap = wide("Tab", &strong) + 18.0;
            right -= cap + 6.0;
            other = area(right, middle - 18.0, cap, 36.0);
            plate(other, 5.0, look::ACCENT, look::PAGE);
            write("Tab", right + 9.0, middle, &strong, look::PAGE);
        }
        self.ivars().other.set(other);
        // Who is told must be readable: rather in smaller letters than cut.
        let room = right - 54.0 - 8.0;
        let sizes = [20.0, 18.0, 16.0, 14.0].map(|size| font(size, Face::Strong));
        let bold = sizes.iter().find(|font| wide(words, font) <= room).unwrap_or(&sizes[3]);
        write(&cut(words, room, bold), 54.0, middle, bold, ink);
    }
}

#[derive(Default)]
pub struct NamesIvars {
    names: RefCell<Vec<Name>>,
    finder: OnceCell<Retained<NSTextField>>,
}

define_class!(
    /// Who could be told, with the field that looks for a name.
    // SAFETY: a view may be subclassed, and `NamesView` has no `Drop`.
    #[unsafe(super(NSView, NSResponder))]
    #[thread_kind = MainThreadOnly]
    #[ivars = NamesIvars]
    pub struct NamesView;

    unsafe impl NSObjectProtocol for NamesView {}

    impl NamesView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _event: &NSEvent) {}

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            let at = self.convertPoint_fromView(event.locationInWindow(), None);
            let row = ((at.y - FIND) / NAME).floor();
            let names = self.ivars().names.borrow();
            let index = (row >= 0.0).then(|| names.get(row as usize)).flatten().map(|n| n.index);
            drop(names);
            index.into_iter().for_each(|index| hear(Input::Row(index)));
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            self.draw();
        }
    }
);

/// What there is room for: the picked one is always in it, and "nobody" is always the last.
fn names(list: &flow::List) -> Vec<Name> {
    let rows = list.rows();
    let people = rows.len() - 1;
    let picked = rows.iter().position(|row| list.is_picked(row)).unwrap_or(people);
    let room = MOST_NAMES - 1;
    let first = picked.min(people.saturating_sub(1)).saturating_sub(room - 1);
    let name = |index: usize| {
        let (shown, open) = match rows[index] {
            flow::Row::Person(person) => (list.name(person), person.reachable),
            flow::Row::Nobody => (flow::COPY.to_owned(), true),
        };
        Name { index, shown, picked: index == picked, open }
    };
    (first..people).take(room).chain([people]).map(name).collect()
}

impl NamesView {
    pub fn new(main: MainThreadMarker) -> Retained<NamesView> {
        let this = NamesView::alloc(main).set_ivars(NamesIvars::default());
        // SAFETY: NSView's own initialiser.
        let this: Retained<NamesView> =
            unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        let finder = NSTextField::wrappingLabelWithString(&NSString::new(), main);
        finder.setEditable(true);
        finder.setSelectable(true);
        finder.setUsesSingleLineMode(true);
        finder.setFont(Some(&font(15.0, Face::Plain)));
        finder.setTextColor(Some(&color(look::HEAD)));
        finder.setPlaceholderAttributedString(Some(&look::hint("Type a name", 15.0)));
        finder.setFocusRingType(objc2_app_kit::NSFocusRingType::None);
        this.addSubview(&finder);
        let _ = this.ivars().finder.set(finder);
        this.setHidden(true);
        this
    }

    pub fn finder(&self) -> &NSTextField {
        self.ivars().finder.get().expect("made in new")
    }

    pub fn show(&self, button: Option<&flow::Button>, all: NSSize) {
        let Some((button, list)) = button.and_then(|b| Some((b, b.list?))) else {
            return self.setHidden(true);
        };
        let names = names(list);
        let high = FIND + NAME * names.len() as f64 + BELOW_NAMES;
        let under = rect(button.place);
        // Over the button, and under it where the button has gone far up.
        let over = under.origin.y - APART - high;
        let y = if over >= APART { over } else { under.origin.y + under.size.height + APART };
        self.setFrame(area(under.origin.x, y.min(all.height - high), under.size.width, high));
        self.finder().setFrame(area(14.0, 14.0, under.size.width - 28.0, 20.0));
        *self.ivars().names.borrow_mut() = names;
        self.setHidden(false);
        self.setNeedsDisplay(true);
    }

    fn draw(&self) {
        let size = self.bounds().size;
        plate(self.bounds(), CORNER, look::PAGE, look::EDGE);
        flat(area(1.0, FIND - 1.0, size.width - 2.0, 1.0), look::LINE);
        let (small, right) = (font(13.0, Face::Plain), size.width - 16.0);
        let Some(context) = NSGraphicsContext::currentContext() else { return };
        context.saveGraphicsState();
        NSBezierPath::bezierPathWithRect(grown(self.bounds(), -1.0)).addClip();
        for (i, name) in self.ivars().names.borrow().iter().enumerate() {
            let top = FIND + NAME * i as f64;
            if name.picked {
                flat(area(0.0, top, size.width, NAME), look::LINE);
            }
            let (face, ink) = match (name.picked, name.open) {
                (true, _) => (Face::Strong, look::HEAD),
                (_, true) => (Face::Plain, look::BODY),
                _ => (Face::Plain, look::MUTED),
            };
            let note = if name.open { "" } else { "No pictures there yet" };
            let (note_at, middle) = (right - wide(note, &small), top + NAME / 2.0);
            write(note, note_at, middle, &small, look::MUTED);
            let letters = font(15.0, face);
            write(&cut(&name.shown, note_at - 24.0, &letters), 16.0, middle, &letters, ink);
        }
        context.restoreGraphicsState();
    }
}
