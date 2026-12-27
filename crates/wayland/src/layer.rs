//! What the flow says stands on the screen, painted from the lowest sheet to the highest: the frozen
//! picture, the dark one, the regions with their numbers, the button, and the comment that is open.

use crate::brush::{
    ACCENT, BODY, Brush, CARD, CHOSEN, EDGE, HEAD, LABEL, LINE, Letters, MUTED, PAGE, RAIL, area,
    grown, middle,
};
use crate::field::Field;
use crate::moves::{Flies, Moves, Pose};
use flow::place::{self, BUTTON_HIGH, FIELD, FIND, LINE_HIGH, NAME, SIGN};
use flow::{Button, Flow, List, Next, Note, Tag};
use gpui::{App, FontWeight, RenderImage, Window, WrappedLine, px};
use marks::{Frame, Point, Rect, Shape, point};
use std::sync::Arc;

/// The colour of the dark sheet.
const DARK: u32 = 0x0C0E0F;

const PLAIN: FontWeight = FontWeight::NORMAL;
const STRONG: FontWeight = FontWeight::SEMIBOLD;
/// The name of a key on its cap.
const KEY: Letters = (15.0, STRONG);

/// `field` is what is being written, the comment or the name that is looked for, and `keys` those that are
/// named to the person.
pub fn paint(
    flow: &Flow,
    field: Option<&Field>,
    named: &[Key],
    moves: &Moves,
    picture: &Arc<RenderImage>,
    window: &mut Window,
    cx: &mut App,
) {
    let (mut view, whole) = (flow.view(), flow.frame().bounds());
    let mut brush = Brush::new(window, cx);
    brush.picture(whole, whole, picture);
    for r in &view.dimmed {
        brush.flat(*r, DARK, moves.dark());
    }
    if let Some(ring) = moves.ring() {
        brush.frame(ring, 8.0, 4.0, None, ACCENT);
    }
    for shape in &view.shapes {
        // The flow makes nothing but regions, and those are frames.
        if let Shape::Frame { rect, radius, width, color } = shape {
            let half = width / 2.0;
            brush.frame(grown(*rect, half), radius + half, *width, None, *color);
        }
    }
    let place_of = |number| Some(view.tags.iter().find(|tag| tag.number == number)?.place);
    // Under the numbers, so that it slips in beneath its own.
    if let Some(flies) = moves.flies()
        && let Some(to) = place_of(flies.number)
    {
        let sheet = home(&brush, flies);
        let now = flies.at(moves, sheet.place, to);
        brush.plate(now, 8.0 * now.height / sheet.place.height, PAGE, EDGE);
        let size = (now.width / sheet.place.width).min(now.height / sheet.place.height);
        brush.seen(size, (middle(sheet.place), middle(now)), 1.0, |brush| words(brush, &sheet));
    }
    for tag in &view.tags {
        let from = |flies: &Flies| home(&brush, flies).place;
        let pose = moves.number(tag.number, tag.place, from);
        self::tag(&mut brush, tag, pose);
    }
    if let Some(button) = &mut view.button {
        let rest = button.place;
        button.place = moves.button(rest);
        self::button(&mut brush, button, flow.frame(), picture);
        if let Some(list) = button.list {
            names(&mut brush, list, field, &rest, flow.frame().height());
        }
    }
    if let Some(note) = &view.note {
        let field = field.filter(|_| note.written);
        match moves.open().zip(place_of(note.index + 1)) {
            Some(((size, clear), root)) => {
                let root = middle(root);
                brush.seen(size, (root, root), clear, |brush| self::note(brush, note, field));
            }
            None => self::note(&mut brush, note, field),
        }
    }
    if !named.is_empty() {
        keys(&mut brush, named, whole);
    }
}

const NUMBER: Letters = (16.0, STRONG);

/// A number on the edge of its region, with a small sign if there are words behind it.
fn tag(brush: &mut Brush, tag: &Tag, pose: Pose) {
    let r = tag.place;
    let (ground, ink) = if tag.active { (ACCENT, PAGE) } else { (PAGE, HEAD) };
    let moved = pose.of(r);
    brush.plate(moved, 6.0, ground, PAGE);
    // The letters grow by as much as the sheet under them, but stay letters.
    let size = (pose.size.0 * pose.size.1).sqrt();
    brush.seen(size, (middle(r), middle(moved)), 1.0, |brush| in_tag(brush, tag, ink));
}

fn in_tag(brush: &mut Brush, tag: &Tag, ink: u32) {
    // Digits and sign are one group in the middle.
    let (r, number) = (tag.place, tag.number.to_string());
    let digits = brush.wide(&number, NUMBER);
    let sign = if tag.signed { SIGN + 6.0 } else { 0.0 };
    let left = r.x + (r.width - sign - digits).round() / 2.0;
    brush.write(&number, left, r.y + r.height / 2.0, NUMBER, ink);
    if tag.signed {
        // A speech bubble of 15 by 13.4, whose tail hangs at the left.
        let zoom = SIGN / 15.0;
        let (x, y) = (left + digits + 6.0, r.y + 8.0);
        let at = |u: f32, v: f32| point(x + u * zoom, y + v * zoom);
        brush.frame(area(x, y, SIGN, 9.9 * zoom), 1.8 * zoom, 0.0, Some(ink), ink);
        brush.fill(&[at(3.4, 9.0), at(3.4, 13.4), at(7.6, 9.0)], ink);
    }
}

/// The open comment: a dark sheet beside its region, and its words in rows on it.
pub struct Sheet {
    pub place: Rect,
    /// Each may be several rows. After each but the last a line ends.
    parts: Vec<WrappedLine>,
    ink: u32,
    /// Where the first row begins. It is above the sheet where there is no room for all.
    left: f32,
    top: f32,
}

const WORDS: Letters = (17.0, PLAIN);
const HIGH: f32 = 25.0;
const SIDE: f32 = 16.0;
const ABOVE: f32 = 11.0;
const BELOW: f32 = 12.0;
const CURSOR: f32 = 21.0;

impl Sheet {
    /// How high a row is.
    pub const ROW: f32 = HIGH;

    /// `field` holds the words while they are written.
    pub fn of(brush: &Brush, note: &Note, field: Option<&Field>) -> Sheet {
        let text = field.map_or(note.text, Field::text);
        let (words, ink) = match (text, field) {
            ("", Some(_)) => ("What about it? You can leave this empty", MUTED),
            ("", None) => ("Click to write", MUTED),
            _ => (text, HEAD),
        };
        let chosen = field.map_or(0..0, Field::chosen);
        let open = field.and_then(Field::open).unwrap_or_default();
        let parts = brush.broken(words, FIELD - 2.0 * SIDE, WORDS, ink, chosen, open);
        let rows: f32 = parts.iter().map(high).sum();
        let room = rows.min(note.place.most - ABOVE - BELOW).max(HIGH);
        let (left, edge, all) = (note.place.left, note.place.edge, room + ABOVE + BELOW);
        let place = area(left, if note.place.up { edge - all } else { edge }, FIELD, all);
        let mut sheet = Sheet { place, parts, ink, left: left + SIDE, top: place.y + ABOVE };
        if let Some(field) = field {
            // No further than that one sees the cursor.
            let cursor = sheet.at(field.cursor()).y - sheet.top;
            let above = field.above.get().max(cursor + HIGH - room).min(cursor);
            field.above.set(above.clamp(0.0, rows - room));
            sheet.top -= field.above.get();
        }
        sheet
    }

    /// Where the row and the letter begin that the cursor stands before. Between two rows it is in the
    /// lower one.
    pub fn at(&self, index: usize) -> Point {
        let (mut start, mut top) = (0, self.top);
        for part in &self.parts {
            if index <= start + part.len() {
                let place = |at| part.position_for_index(at, px(HIGH)).unwrap_or_default();
                let (here, own) = (index - start, place(index - start));
                let next =
                    part.text[here..].chars().next().map(|next| place(here + next.len_utf8()));
                let (x, y) = match next.filter(|next| next.y > own.y) {
                    Some(next) => (0.0, next.y),
                    None => (own.x.as_f32(), own.y),
                };
                return point(self.left + x, top + y.as_f32());
            }
            start += part.len() + 1;
            top += high(part);
        }
        // Beyond the words, or none are written: the hint stands there.
        point(self.left, self.top)
    }

    /// The letter that is nearest to this place, in the row at its height.
    pub fn nearest(&self, at: Point) -> usize {
        let (mut start, mut top) = (0, self.top);
        for (i, part) in self.parts.iter().enumerate() {
            if at.y < top + high(part) || i + 1 == self.parts.len() {
                let down = (at.y - top).clamp(0.0, high(part) - 1.0);
                let place = gpui::point(px((at.x - self.left).max(0.0)), px(down));
                let (Ok(near) | Err(near)) = part.closest_index_for_position(place, px(HIGH));
                // Behind a row that goes on in the next one there is only the end of its last letter.
                let is_below = self.at(start + near).y > top + down;
                let last = part.text[..near].chars().next_back().filter(|_| is_below);
                return start + near - last.map_or(0, char::len_utf8);
            }
            start += part.len() + 1;
            top += high(part);
        }
        0
    }

    /// The end of the row at the height of `at`, on the left or on the right, and the row above it or
    /// below.
    pub fn end_of_row(&self, at: Point, left: bool) -> usize {
        self.nearest(point(if left { self.left } else { self.left + FIELD }, at.y + HIGH / 2.0))
    }

    pub fn next_row(&self, at: Point, back: bool, aim: f32) -> Option<usize> {
        let y = at.y + if back { -HIGH / 2.0 } else { HIGH * 1.5 };
        let rows: f32 = self.parts.iter().map(high).sum();
        (self.top..self.top + rows).contains(&y).then(|| self.nearest(point(aim, y)))
    }
}

/// The comment that flies, as it was before.
fn home(brush: &Brush, flies: &Flies) -> Sheet {
    let (index, text) = (flies.number - 1, flies.text.as_str());
    let written = flies.field.is_some();
    Sheet::of(brush, &Note { index, text, written, place: flies.place }, flies.field.as_ref())
}

fn words(brush: &mut Brush, sheet: &Sheet) {
    let mut top = sheet.top;
    for part in &sheet.parts {
        if brush.is_plain() {
            brush.lines(part, sheet.left, top, HIGH);
        } else {
            for (i, row) in rows(part).into_iter().enumerate() {
                let middle = top + (i as f32 + 0.5) * HIGH;
                brush.write(row, sheet.left, middle, WORDS, sheet.ink);
            }
        }
        top += high(part);
    }
}

/// What stands in each row.
fn rows(part: &WrappedLine) -> Vec<&str> {
    let starts =
        part.wrap_boundaries().iter().map(|at| part.runs()[at.run_ix].glyphs[at.glyph_ix].index);
    let ends: Vec<_> = [0].into_iter().chain(starts).chain([part.len()]).collect();
    ends.windows(2).map(|ends| &part.text[ends[0]..ends[1]]).collect()
}

fn high(part: &WrappedLine) -> f32 {
    (part.wrap_boundaries().len() + 1) as f32 * HIGH
}

fn note(brush: &mut Brush, note: &Note, field: Option<&Field>) {
    let sheet = Sheet::of(brush, note, field);
    let r = sheet.place;
    brush.plate(r, 8.0, PAGE, EDGE);
    brush.within(area(r.x, r.y + 1.0, r.width, r.height - 2.0), |brush| {
        words(brush, &sheet);
        if let Some(field) = field {
            let at = if field.text().is_empty() { 0 } else { field.cursor() };
            let at = sheet.at(at);
            brush.flat(area(at.x, at.y + (HIGH - CURSOR) / 2.0, 2.0, CURSOR), ACCENT, 1.0);
        }
    });
}

/// The cap of a key, what it does, and whether it is the one that matters most.
pub type Key = (&'static str, &'static str, bool);
/// While somebody is new here.
pub const FIRST: &[Key] = &[
    ("Click", "or drag over what you mean", true),
    ("Shift", "Hold it to copy and go", false),
    ("Esc", "Leave", false),
];
/// Before words are thrown away.
pub const AGAIN: &[Key] = &[("Esc", "again to leave, your words go", true)];

fn keys(brush: &mut Brush, keys: &[Key], screen: Rect) {
    const NAME: Letters = (14.0, STRONG);
    const DOES: Letters = (14.0, PLAIN);
    const CAP: f32 = 28.0;
    const GAP: f32 = 24.0;
    let wide = |brush: &Brush, (name, does, _): &Key| {
        ((brush.wide(name, NAME) + 18.0).max(CAP), brush.wide(does, DOES))
    };
    let wides: Vec<_> = keys.iter().map(|key| wide(brush, key)).collect();
    let all: f32 = wides.iter().map(|(cap, does)| cap + 8.0 + does + GAP).sum::<f32>() - GAP + 32.0;
    let place = area(((screen.width - all) / 2.0).round(), screen.height - 120.0, all, 52.0);
    brush.plate(place, 11.5, CARD, LINE);
    let (mut left, middle) = (place.x + 16.0, place.y + place.height / 2.0);
    for ((name, does, first), (cap, wide)) in keys.iter().zip(wides) {
        let (inside, edge, ink) = if *first { (ACCENT, ACCENT, PAGE) } else { (RAIL, EDGE, HEAD) };
        brush.plate(area(left, middle - CAP / 2.0, cap, CAP), 6.0, inside, edge);
        brush.write(name, left + (cap - brush.wide(name, NAME)) / 2.0, middle, NAME, ink);
        brush.write(does, left + cap + 8.0, middle, DOES, BODY);
        left += cap + 8.0 + wide + GAP;
    }
}

/// The next step, and under it what goes along.
fn button(brush: &mut Brush, button: &Button, frame: &Frame, picture: &Arc<RenderImage>) {
    const LETTERS: Letters = (13.0, PLAIN);
    const OUT: &str = "Hide the name";
    let r = button.place;
    brush.plate(r, 9.0, PAGE, EDGE);
    next(brush, button);

    let small = area(r.x + 8.0, r.y + BUTTON_HIGH + 4.0, 38.0, LINE_HIGH - 8.0);
    brush.plate(grown(small, 1.0), 2.0, CARD, LINE);
    crop(brush, button.crop, small, frame, picture);
    let (left, middle) = (small.x + small.width + 9.0, r.y + BUTTON_HIGH + LINE_HIGH / 2.0);
    let Some(program) = button.program else {
        return brush.write("This part goes along", left, middle, LETTERS, LABEL);
    };
    brush.write(&format!("With the name {program}"), left, middle, LETTERS, LABEL);
    let wide = brush.wide(OUT, LETTERS) + 14.0;
    let out = area(r.x + r.width - 8.0 - wide, middle - 11.0, wide, 22.0);
    brush.plate(out, 5.0, PAGE, EDGE);
    brush.write(OUT, out.x + 7.0, middle, LETTERS, BODY);
}

/// The cap of the key for somebody else. It is there only while Enter would tell.
pub fn tab(brush: &Brush, button: &Button) -> Option<Rect> {
    let (r, wide) = (button.place, brush.wide("Tab", KEY) + 18.0);
    let left = r.x + r.width - 10.0 - brush.wide("Enter", KEY) - 24.0 - wide - 6.0;
    let is_there = button.can_choose && matches!(button.next, Next::Go(_));
    is_there.then(|| area(left, r.y + BUTTON_HIGH / 2.0 - 18.0, wide, 36.0))
}

fn next(brush: &mut Brush, button: &Button) {
    let go = Rect { height: BUTTON_HIGH, ..button.place };
    let (words, filled, key) = match &button.next {
        Next::Go(words) => (words, true, true),
        Next::First(words) => (words, false, true),
        Next::Wait(words) => (words, false, false),
    };
    if filled {
        brush.plate(go, 9.0, ACCENT, ACCENT);
    } else if key {
        brush.frame(go, 9.0, 1.5, None, ACCENT);
    }
    let middle = go.y + go.height / 2.0;
    let ink = if filled { PAGE } else { HEAD };
    brush.sign(area(go.x + 14.0, middle - 14.0, 28.0, 28.0), ink);
    let mut right = go.x + go.width - 10.0;
    if key {
        let cap = brush.wide("Enter", KEY) + 24.0;
        right -= cap;
        let (inside, ink) = if filled { (PAGE, ACCENT) } else { (ACCENT, PAGE) };
        brush.plate(area(right, middle - 18.0, cap, 36.0), 5.0, inside, inside);
        brush.write("Enter", right + 12.0, middle, KEY, ink);
    }
    if let Some(cap) = tab(brush, button) {
        right = cap.x;
        brush.plate(cap, 5.0, ACCENT, PAGE);
        brush.write("Tab", cap.x + 9.0, middle, KEY, PAGE);
    }
    // Who is told must be readable: rather in smaller letters than cut.
    let left = go.x + 54.0;
    let room = right - left - 8.0;
    let sizes = [20.0, 18.0, 16.0, 14.0].map(|size| (size, STRONG));
    let fits = |letters: &&Letters| brush.wide(words, **letters) <= room;
    let letters = *sizes.iter().find(fits).unwrap_or(&sizes[3]);
    let words = brush.cut(words, room, letters);
    brush.write(&words, left, middle, letters, ink);
}

/// Who could be told, under the field that looks for a name.
fn names(brush: &mut Brush, list: &List, field: Option<&Field>, button: &Rect, screen: f32) {
    const FINDS: Letters = (15.0, PLAIN);
    const SMALL: Letters = (13.0, PLAIN);
    let names = list.names();
    let all = place::names(button, names.len(), screen);
    brush.plate(all, 9.0, PAGE, EDGE);
    let (left, middle) = (all.x + 16.0, all.y + FIND / 2.0);
    let none = Field::default();
    let field = field.unwrap_or(&none);
    let finds = field.text();
    if finds.is_empty() {
        brush.write("Type a name", left, middle, FINDS, MUTED);
    }
    let room = all.width - 36.0;
    let to = |brush: &Brush, index| left + brush.wide(&finds[..index], FINDS).min(room);
    let (from, end) = (to(brush, field.chosen().start), to(brush, field.chosen().end));
    brush.flat(area(from, middle - 10.0, end - from, 20.0), CHOSEN, 1.0);
    let typed = brush.cut(finds, room, FINDS);
    brush.write(&typed, left, middle, FINDS, HEAD);
    let cursor = to(brush, field.cursor());
    brush.flat(area(cursor, middle - 9.0, 2.0, 18.0), ACCENT, 1.0);
    brush.flat(area(all.x + 1.0, all.y + FIND - 1.0, all.width - 2.0, 1.0), LINE, 1.0);
    for (i, name) in names.iter().enumerate() {
        let row = area(all.x + 1.0, all.y + FIND + NAME * i as f32, all.width - 2.0, NAME);
        if name.picked {
            brush.flat(row, LINE, 1.0);
        }
        let (weight, ink) = match (name.picked, name.open) {
            (true, _) => (STRONG, HEAD),
            (_, true) => (PLAIN, BODY),
            _ => (PLAIN, MUTED),
        };
        let (middle, mut right) = (row.y + NAME / 2.0, row.x + row.width - 15.0);
        if !name.open {
            const NOTE: &str = "No pictures there yet";
            right -= brush.wide(NOTE, SMALL);
            brush.write(NOTE, right, middle, SMALL, MUTED);
        }
        let shown = brush.cut(&name.shown, right - all.x - 24.0, (15.0, weight));
        brush.write(&shown, all.x + 16.0, middle, (15.0, weight), ink);
    }
}

/// The part of the picture that goes along, as large as it fits into `small`.
fn crop(brush: &mut Brush, crop: Rect, small: Rect, frame: &Frame, picture: &Arc<RenderImage>) {
    let zoom = (small.width / crop.width).min(small.height / crop.height);
    let (width, height) = (crop.width * zoom, crop.height * zoom);
    let x = small.x + ((small.width - width) / 2.0).round();
    let y = small.y + ((small.height - height) / 2.0).round();
    let all = frame.bounds();
    let whole = area(x - crop.x * zoom, y - crop.y * zoom, all.width * zoom, all.height * zoom);
    brush.picture(area(x, y, width, height), whole, picture);
}
