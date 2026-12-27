//! Words that are being written, the cursor in them, and what is chosen. The desk, an input method and
//! GPUI count letters in UTF-16; here all is counted in bytes, and a step is what a person takes for one
//! letter.

use std::cell::Cell;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub struct Field {
    text: String,
    /// Where the cursor is, and where the choosing began: the same place if nothing is chosen.
    head: usize,
    tail: usize,
    /// What an input method has not decided yet.
    open: Option<Range<usize>>,
    /// How far from the left the cursor wants to stay on its way through the rows.
    pub aim: Option<f32>,
    /// How much of a long text is above the edge of its field.
    pub above: Cell<f32>,
}

impl Field {
    /// The cursor behind the words.
    pub fn of(text: &str) -> Field {
        Field { text: text.to_owned(), head: text.len(), tail: text.len(), ..Field::default() }
    }

    /// Not all of it was taken: what is left, and the cursor where it was, if that is still there.
    pub fn keep(&mut self, text: &str) {
        self.text = text.to_owned();
        self.open = None;
        let head = self.near(self.head);
        self.go(head, false);
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn cursor(&self) -> usize {
        self.head
    }

    pub fn chosen(&self) -> Range<usize> {
        self.head.min(self.tail)..self.head.max(self.tail)
    }

    pub fn open(&self) -> Option<Range<usize>> {
        self.open.clone()
    }

    /// The cursor goes there, and takes along what lies between if it `chooses`.
    pub fn go(&mut self, to: usize, chooses: bool) {
        self.head = self.near(to);
        if !chooses {
            self.tail = self.head;
        }
        (self.open, self.aim) = (None, None);
    }

    pub fn choose(&mut self, r: Range<usize>) {
        self.go(r.start, false);
        self.go(r.end, true);
    }

    pub fn choose_word(&mut self, at: usize) {
        let words = self.text.split_word_bound_indices().map(|(i, word)| i..i + word.len());
        if let Some(word) = words.take_while(|word| word.start <= at).last() {
            self.choose(word);
        }
    }

    /// `text` in the place of what is undecided, or else of what is chosen.
    pub fn put(&mut self, text: &str) {
        let r = self.open.take().unwrap_or_else(|| self.chosen());
        self.text.replace_range(r.clone(), text);
        self.go(r.start + text.len(), false);
    }

    /// The same, and it is not decided yet. `chosen` counts from the beginning of `text`.
    pub fn put_open(&mut self, text: &str, chosen: Option<Range<usize>>) {
        self.put(text);
        let (start, end) = (self.head - text.len(), self.head);
        if let Some(r) = chosen {
            let inside = |at| start + bytes(text, at);
            self.choose(inside(r.start)..inside(r.end));
        }
        self.open = (!text.is_empty()).then_some(start..end);
    }

    pub fn decide(&mut self) {
        self.open = None;
    }

    /// Takes away what is chosen, or else all between the cursor and `to`.
    pub fn erase(&mut self, to: usize) {
        if self.chosen().is_empty() {
            self.go(to, true);
        }
        self.put("");
    }

    /// The next letter or word on this side of the cursor.
    pub fn step(&self, back: bool, by_word: bool) -> usize {
        let (before, after) = self.text.split_at(self.head);
        let is_blank = |part: &str| part.trim().is_empty();
        let far = match (back, by_word) {
            (true, false) => before.graphemes(true).next_back().map_or(0, str::len),
            (false, false) => after.graphemes(true).next().map_or(0, str::len),
            (true, true) => {
                let mut words = before.split_word_bounds().rev();
                reach(&mut words, is_blank)
            }
            (false, true) => reach(&mut after.split_word_bounds(), is_blank),
        };
        if back { self.head - far } else { self.head + far }
    }

    /// From UTF-16, for whoever counts in it, and back.
    pub fn bytes_of(&self, r: &Range<usize>) -> Range<usize> {
        bytes(&self.text, r.start)..bytes(&self.text, r.end)
    }

    pub fn in_16(&self, r: &Range<usize>) -> Range<usize> {
        let count = |to: usize| self.text[..to].encode_utf16().count();
        count(r.start)..count(r.end)
    }

    /// The last place up to `at` where a letter begins.
    fn near(&self, at: usize) -> usize {
        let mut at = at.min(self.text.len());
        while !self.text.is_char_boundary(at) {
            at -= 1;
        }
        at
    }
}

/// As far as the end of the first part that is not blank.
fn reach(parts: &mut dyn Iterator<Item = &str>, is_blank: impl Fn(&str) -> bool) -> usize {
    let mut far = 0;
    for part in parts {
        far += part.len();
        if !is_blank(part) {
            break;
        }
    }
    far
}

fn bytes(text: &str, units: usize) -> usize {
    let mut count = 0;
    let past = |(_, letter): &(usize, char)| {
        count += letter.len_utf16();
        count > units
    };
    text.char_indices().find(past).map_or(text.len(), |(at, _)| at)
}
