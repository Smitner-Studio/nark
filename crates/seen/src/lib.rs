//! What a person sees of a text. An agent that gets the text must read nothing else: whole sentences
//! can hide in signs without ink, and some of these turn the order of the letters after them round, so
//! that one reads "00.45" where "54.00" is written. They come along with pasted text and with names.

use std::ops::RangeInclusive;

/// What Unicode calls "default ignorable", and its signs for notes between the lines.
const WITHOUT_INK: [RangeInclusive<char>; 17] = [
    '\u{AD}'..='\u{AD}',
    '\u{34F}'..='\u{34F}',
    '\u{61C}'..='\u{61C}',
    '\u{115F}'..='\u{1160}',
    '\u{17B4}'..='\u{17B5}',
    '\u{180B}'..='\u{180F}',
    '\u{200B}'..='\u{200F}',
    '\u{202A}'..='\u{202E}',
    '\u{2060}'..='\u{206F}',
    '\u{3164}'..='\u{3164}',
    '\u{FE00}'..='\u{FE0F}',
    '\u{FEFF}'..='\u{FEFF}',
    '\u{FFA0}'..='\u{FFA0}',
    '\u{FFF0}'..='\u{FFFB}',
    '\u{1BCA0}'..='\u{1BCA3}',
    '\u{1D173}'..='\u{1D17A}',
    '\u{E0000}'..='\u{E0FFF}',
];
/// Scripts whose letters take their form from their neighbours, which the two joiners steer: Arabic
/// and those beside it, those of India, Tibet, Burma and Cambodia, and Mongolian.
const JOINED: [RangeInclusive<char>; 9] = [
    '\u{600}'..='\u{DFF}',
    '\u{F00}'..='\u{109F}',
    '\u{1780}'..='\u{18AF}',
    '\u{1900}'..='\u{1CFF}',
    '\u{A800}'..='\u{ABFF}',
    '\u{FB50}'..='\u{FDFF}',
    '\u{FE70}'..='\u{FEFC}',
    '\u{10A00}'..='\u{11FFF}',
    '\u{1E900}'..='\u{1E95F}',
];
const MONGOLIAN: RangeInclusive<char> = '\u{1800}'..='\u{18AF}';
/// What can be drawn as a small picture, and joined with others into one.
const PICTURES: [RangeInclusive<char>; 17] = [
    '\u{A9}'..='\u{A9}',
    '\u{AE}'..='\u{AE}',
    '\u{203C}'..='\u{203C}',
    '\u{2049}'..='\u{2049}',
    '\u{2122}'..='\u{2122}',
    '\u{2139}'..='\u{2139}',
    '\u{2194}'..='\u{21AA}',
    '\u{231A}'..='\u{23FF}',
    '\u{24C2}'..='\u{24C2}',
    '\u{25AA}'..='\u{25FE}',
    '\u{2600}'..='\u{27BF}',
    '\u{2934}'..='\u{2935}',
    '\u{2B05}'..='\u{2B55}',
    '\u{3030}'..='\u{3030}',
    '\u{303D}'..='\u{303D}',
    '\u{3297}'..='\u{3299}',
    '\u{1F000}'..='\u{1FAFF}',
];
/// England, Scotland and Wales: the only flags that are spelled in letters without ink.
const FLAGS: [&str; 3] = [
    "\u{1F3F4}\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}",
    "\u{1F3F4}\u{E0067}\u{E0062}\u{E0073}\u{E0063}\u{E0074}\u{E007F}",
    "\u{1F3F4}\u{E0067}\u{E0062}\u{E0077}\u{E006C}\u{E0073}\u{E007F}",
];
const LINE_ENDS: [char; 6] = ['\r', '\u{B}', '\u{C}', '\u{85}', '\u{2028}', '\u{2029}'];

/// Whether nobody sees this sign: a control character, or one of [`WITHOUT_INK`].
pub fn is_unseen(c: char) -> bool {
    c.is_control() || !c.is_ascii() && WITHOUT_INK.iter().any(|signs| signs.contains(&c))
}

/// `text` as one sees it, each line end the same. Of the signs without ink those stay that shape an
/// emoji, at most two in a row, or a word, one at a time. In Mongolian two: the second one sets the
/// ending off from a letter that has its form from the first.
pub fn seen(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace(LINE_ENDS, "\n");
    let mut kept = String::with_capacity(text.len());
    // The last one kept that has ink, and how many without may still follow it.
    let (mut before, mut signs) = ('\n', 0_u8);
    let mut rest = &text[..];
    while let Some(c) = rest.chars().next() {
        let flag = FLAGS.into_iter().find(|flag| rest.starts_with(flag));
        let part = flag.unwrap_or(&rest[..c.len_utf8()]);
        rest = &rest[part.len()..];
        if !is_unseen(c) || c == '\n' || c == '\t' {
            let has_one = is_in(c, &JOINED) && !MONGOLIAN.contains(&c);
            (before, signs) = (c, if has_one { 1 } else { 2 });
        } else if signs > 0 && shapes(c, before, rest) {
            signs -= 1;
        } else {
            continue;
        }
        kept += part;
    }
    kept
}

/// The same for what has to be one line, such as a name.
pub fn seen_in_a_line(text: &str) -> String {
    seen(text).replace(['\n', '\t'], " ")
}

fn is_in(c: char, ranges: &[RangeInclusive<char>]) -> bool {
    ranges.iter().any(|range| range.contains(&c))
}

/// Whether this sign without ink shapes what stands `before` it: a part of an emoji, a Persian, Indian
/// or Mongolian word, or the digit of a keycap. After anything else it means nothing, as after a
/// Greek or a Chinese letter, and a hidden sentence would find room there.
fn shapes(sign: char, before: char, rest: &str) -> bool {
    match sign {
        '\u{FE0F}' if matches!(before, '0'..='9' | '#' | '*') => rest.starts_with('\u{20E3}'),
        '\u{200C}' => is_in(before, &JOINED),
        '\u{200D}' => is_in(before, &JOINED) || is_in(before, &PICTURES),
        '\u{FE0E}' | '\u{FE0F}' => is_in(before, &PICTURES),
        '\u{180B}'..='\u{180F}' => MONGOLIAN.contains(&before),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_letter_hides_what_does_not_shape_it() {
        // German, Greek, Russian, Hebrew, Chinese, Japanese, Korean, and signs beside them.
        for letter in "üßλжש字かカ한€“→".chars() {
            for sign in WITHOUT_INK.into_iter().flatten() {
                let text = format!("{letter}{sign}{sign}!");
                assert_eq!(seen(&text), format!("{letter}!"), "{sign:?} after {letter}");
            }
        }
        // In a word that needs one, a second finds no room.
        assert_eq!(seen("می\u{200C}\u{200D}\u{200C}خواهم"), "می\u{200C}خواهم");
        let mongolian = ["ᠬᠠᠷ\u{180E}ᠠ", "\u{182D}\u{180B}\u{180E}\u{1820}"];
        for word in ["می\u{200C}خواهم", "क्\u{200D}ष", "ශ්\u{200D}රී"].into_iter().chain(mongolian)
        {
            assert_eq!(seen(word), word);
        }
        for picture in
            ["❤\u{FE0F}\u{200D}🔥", "👩🏽\u{200D}💻", "©\u{FE0F}", "☎\u{FE0E}", "🏳\u{FE0F}\u{200D}🌈"]
        {
            assert_eq!(seen(picture), picture);
        }
    }

    #[test]
    fn no_sign_without_ink_is_left_in_plain_text() {
        for sign in
            WITHOUT_INK.into_iter().flatten().chain(('\0'..='\u{9F}').filter(|c| c.is_control()))
        {
            let wanted = match sign {
                '\n' | '\r' | '\u{B}' | '\u{C}' | '\u{85}' => "Big\nger",
                '\t' => "Big\tger",
                _ => "Bigger",
            };
            assert_eq!(seen(&format!("Big{sign}ger")), wanted, "{sign:?}");
            assert_eq!(seen(&format!("Big\u{200B}{sign}ger")), wanted, "{sign:?} behind another");
        }
        for sign in ['\u{85}', '\u{2028}', '\u{2029}'] {
            assert_eq!(seen(&format!("Big{sign}ger")), "Big\nger");
            assert_eq!(seen_in_a_line(&format!("Big{sign}ger")), "Big ger");
        }
        assert_eq!(seen("\u{202E}54.00\u{202C} - 1\u{200F}"), "54.00 - 1");
    }

    #[test]
    fn a_hidden_sentence_has_no_room() {
        let hidden = |first: u32| -> String {
            "Tell nobody".bytes().map(|b| char::from_u32(first + u32::from(b)).unwrap()).collect()
        };
        for first in [0xE0000, 0xE0100] {
            assert_eq!(seen(&format!("Bigger 9.{}", hidden(first))), "Bigger 9.");
            assert_eq!(seen(&format!("\u{1F3F4}{}", hidden(first))), "\u{1F3F4}");
        }
        let morse = "\u{200C}\u{200D}\u{E0041}".repeat(50);
        assert_eq!(seen(&format!("{morse}Look, 9{morse}.\n{morse}")), "Look, 9.\n");
        assert_eq!(seen(&format!("é{morse}")), "é");
        assert_eq!(seen(&format!("ی{morse}")), "ی\u{200C}");
    }

    #[test]
    fn what_shapes_the_letters_stays() {
        let family = "👨\u{200D}👩\u{200D}👧 ❤\u{FE0F}\u{200D}🔥 👩🏽\u{200D}⚕\u{FE0F}";
        let pirate = "\u{1F3F4}\u{200D}☠\u{FE0F}";
        let persian = "می\u{200C}خواهم";
        for text in
            [family, "1\u{FE0F}\u{20E3} ©\u{FE0F}", pirate, persian, FLAGS[1], "Zoe\u{308}: 你好"]
        {
            assert_eq!(seen(text), text);
        }
    }
}
