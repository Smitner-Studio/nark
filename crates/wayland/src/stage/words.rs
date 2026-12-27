//! The hand in the words: keys, letters, an input method, the clipboard and the mouse. The flow gets the
//! whole text after each change, and says so if it took less.

use super::{Held, Stage, place};
use crate::brush::{Brush, area, bounds};
use crate::clipboard;
use crate::field::Field;
use crate::layer::Sheet;
use flow::{Input, State};
use gpui::{
    Bounds, ClipboardItem, Context, EntityInputHandler, KeyDownEvent, MouseDownEvent, Pixels,
    UTF16Selection, Window,
};
use marks::Point;
use std::ops::Range;

impl Stage {
    /// The flow says what the comment holds.
    pub(super) fn take_words(&mut self, text: &str) {
        match &mut self.field {
            // An input method is at work on it, and what it decides is told again.
            Some(field) if field.open().is_some() => {}
            Some(field) => field.keep(text),
            None => self.field = Some(Field::of(text)),
        }
    }

    pub(super) fn is_choosing(&self) -> bool {
        *self.flow.borrow().state() == State::Choosing
    }

    /// Whether leaving now would cost somebody their words.
    pub(super) fn has_words(&self) -> bool {
        let signed = self.flow.borrow().view().tags.iter().any(|tag| tag.signed);
        signed || self.field.as_ref().is_some_and(|field| !field.text().trim().is_empty())
    }

    /// The comment as it lies there while it is written.
    fn sheet(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Sheet> {
        let flow = self.flow.borrow();
        let note = flow.view().note.filter(|note| note.written)?;
        Some(Sheet::of(&Brush::new(window, cx), &note, Some(self.field.as_ref()?)))
    }

    /// Whether the key was for the words.
    pub(super) fn key_in_words(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let (key, with) = (event.keystroke.key.as_str(), event.keystroke.modifiers);
        if with.alt || with.platform {
            return false;
        }
        if matches!((key, with.control, with.shift), ("v", true, _) | ("insert", false, true)) {
            match cx.read_from_clipboard().map(|item| item.text()) {
                Some(Some(text)) => self.write(&text, window, cx),
                // A picture cannot go into a comment, so the program below is meant.
                Some(None) if !self.has_words() => self.hear(Input::Escape, window, cx),
                _ => {}
            }
            return true;
        }
        let chooses_name = self.is_choosing();
        let moved = match key {
            "up" | "down" | "home" | "end" if !with.control && !chooses_name => {
                self.by_row(key, window, cx)
            }
            _ => None,
        };
        let Some(field) = &mut self.field else { return false };
        let all = field.text().len();
        match key {
            "left" | "right" if !with.control && !with.shift && !field.chosen().is_empty() => {
                let chosen = field.chosen();
                field.go(if key == "left" { chosen.start } else { chosen.end }, false);
            }
            "left" | "right" => field.go(field.step(key == "left", with.control), with.shift),
            "home" | "end" => {
                field.go(moved.unwrap_or(if key == "home" { 0 } else { all }), with.shift);
            }
            "up" | "down" if !chooses_name => {
                let aim = field.aim;
                field.go(moved.unwrap_or(if key == "up" { 0 } else { all }), with.shift);
                field.aim = aim;
            }
            "a" if with.control => field.choose(0..all),
            "c" | "x" if with.control => {
                let words = &field.text()[field.chosen()];
                if words.is_empty() {
                    return true;
                }
                if let Err(why) = clipboard::copy_words(words) {
                    // What is not on the clipboard is not taken away.
                    eprintln!("nark-linux: {why}");
                } else if key == "x" {
                    field.erase(0);
                    self.tell(window, cx);
                }
            }
            "backspace" | "delete" => {
                field.erase(field.step(key == "backspace", with.control));
                self.tell(window, cx);
            }
            "enter" if with.shift && !chooses_name => self.write("\n", window, cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    /// Where a key leads that goes by the rows as they are seen.
    fn by_row(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> Option<usize> {
        let sheet = self.sheet(window, cx)?;
        let field = self.field.as_mut()?;
        let at = sheet.at(field.cursor());
        if matches!(key, "home" | "end") {
            return Some(sheet.end_of_row(at, key == "home"));
        }
        let aim = *field.aim.get_or_insert(at.x);
        sheet.next_row(at, key == "up", aim)
    }

    /// Letters at the cursor, or the first ones of a new comment.
    fn write(&mut self, letters: &str, window: &mut Window, cx: &mut Context<Self>) {
        let one_row = self.is_choosing();
        let plain = letters.replace("\r\n", "\n").replace(['\r', '\t'], " ");
        let plain = if one_row { plain.replace('\n', " ") } else { plain };
        let plain = plain.replace(|letter: char| letter.is_control() && letter != '\n', "");
        match &mut self.field {
            Some(field) => {
                field.put(&plain);
                self.tell(window, cx);
            }
            // A space alone begins no comment.
            None if plain.trim().is_empty() => {}
            None => self.hear(Input::Letters(plain), window, cx),
        }
    }

    fn tell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.asks = false;
        let Some(field) = &self.field else { return };
        self.hear(Input::Text(field.text().to_owned()), window, cx);
        cx.notify();
    }

    pub(super) fn is_on_words(
        &self,
        at: Point,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.sheet(window, cx).is_some_and(|sheet| sheet.place.contains(at))
    }

    /// One click for the cursor, two for a word, three for all. Whether it was on the words.
    pub(super) fn press_words(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let at = place(event.position);
        let Some(sheet) = self.sheet(window, cx) else { return false };
        let Some(field) = self.field.as_mut().filter(|_| sheet.place.contains(at)) else {
            return false;
        };
        let near = sheet.nearest(at);
        match event.click_count {
            0 | 1 => field.go(near, event.modifiers.shift),
            2 => field.choose_word(near),
            _ => field.choose(0..field.text().len()),
        }
        // A hand that shakes after two clicks does not lose the word.
        self.held = Some(if event.click_count < 2 { Held::Words } else { Held::Names });
        cx.notify();
        true
    }

    pub(super) fn drag_words(&mut self, at: Point, window: &mut Window, cx: &mut Context<Self>) {
        let near = self.sheet(window, cx).map(|sheet| sheet.nearest(at));
        if let (Some(field), Some(near)) = (&mut self.field, near) {
            field.go(near, true);
            cx.notify();
        }
    }
}

/// What the desk and an input method ask of whoever takes letters. Every letter comes in here.
impl EntityInputHandler for Stage {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let field = self.field.as_ref()?;
        let range = field.bytes_of(&range);
        *adjusted = Some(field.in_16(&range));
        Some(field.text()[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let none = Field::default();
        let field = self.field.as_ref().unwrap_or(&none);
        let chosen = field.chosen();
        let reversed = !chosen.is_empty() && field.cursor() == chosen.start;
        Some(UTF16Selection { range: field.in_16(&chosen), reversed })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let field = self.field.as_ref()?;
        Some(field.in_16(&field.open()?))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(field) = &mut self.field {
            field.decide();
            self.tell(window, cx);
        }
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let (Some(field), Some(range)) = (&mut self.field, range) {
            field.choose(field.bytes_of(&range));
        }
        self.write(text, window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        chosen: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.field.is_none() && !text.is_empty() {
            self.hear(Input::Letters(String::new()), window, cx);
        }
        let Some(field) = &mut self.field else { return };
        if let Some(range) = range {
            field.choose(field.bytes_of(&range));
        }
        field.put_open(text, chosen);
        self.tell(window, cx);
    }

    /// Where an input method opens its list.
    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let sheet = self.sheet(window, cx)?;
        let at = sheet.at(self.field.as_ref()?.bytes_of(&range).start);
        Some(bounds(area(at.x, at.y, 2.0, Sheet::ROW)))
    }

    fn character_index_for_point(
        &mut self,
        at: gpui::Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let near = self.sheet(window, cx)?.nearest(place(at));
        Some(self.field.as_ref()?.in_16(&(0..near)).end)
    }

    fn paste(&mut self, item: ClipboardItem, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = item.text() {
            self.write(&text, window, cx);
        }
    }
}
