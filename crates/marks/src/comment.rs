//! What a comment holds: nothing that nobody sees, and no more than a picture has room for.

use seen::seen;

/// So many letters, and each line counts as [`LINE`] of them at least. A log of ten thousand lines
/// would make a picture no program opens, and take the memory of the whole machine.
const ROOM: usize = 2400;
const LINE: usize = 30;
const CUT: &str = " [cut here: a comment has no more room]";

/// `text` as a comment keeps it.
pub(crate) fn kept(text: &str) -> String {
    let text = seen(text);
    let text = match end_of_room(&text) {
        Some(_) => without_cut(&text),
        None => text.strip_suffix(CUT).unwrap_or(&text),
    };
    match end_of_room(text) {
        Some(end) => text[..end].to_owned() + CUT,
        None => text.to_owned(),
    }
}

/// Without what is left of an earlier [`CUT`] at the end, so that one Backspace takes all of it away.
fn without_cut(text: &str) -> &str {
    let left = (8..=CUT.len()).rev().find(|part| text.ends_with(&CUT[..*part]));
    &text[..text.len() - left.unwrap_or(0)]
}

/// Where the first letter stands that has no room. None if all have.
fn end_of_room(text: &str) -> Option<usize> {
    let (mut used, mut in_line) = (0, 0);
    text.char_indices().find_map(|(at, c)| {
        let is_end = c == '\n';
        used += if is_end { LINE.max(in_line + 1) - in_line } else { 1 };
        in_line = if is_end { 0 } else { in_line + 1 };
        (used > ROOM).then_some(at)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comment_has_an_end_and_says_so() {
        let most = "é".repeat(ROOM);
        assert_eq!(kept(&most), most);
        let cut = most.clone() + CUT;
        assert_eq!(kept(&(most.clone() + "é")), cut);
        assert_eq!(kept(&(cut.clone() + "é")), cut, "said once, however much more is typed");
        assert_eq!(kept(&cut[..cut.len() - 1]), most, "one Backspace takes the remark away");
        let shorter = cut.replacen('é', "", 1);
        assert_eq!(kept(&shorter), most[2..], "with room again, nothing is said any more");

        // A line that ends early takes a whole one of the picture, however it ends.
        for end in ["\n", "\r\n", "\u{2028}"] {
            let lines = kept(&format!("a{end}").repeat(10_000)).matches('\n').count();
            assert_eq!(lines, ROOM / LINE);
        }
        assert_eq!(kept("Not [cut he"), "Not [cut he", "what one writes oneself stays");
    }
}
