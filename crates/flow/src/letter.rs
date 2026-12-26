//! What is said with a picture: the words, and the same as data.

use crate::Take;
use crate::regions::{comment, is_whole, place};
use marks::{Frame, Mark, Rect};
use serde_json::{Value, json};

/// Whoever reads the letter goes by it, word for word.
const OPENING: &str = "From Nark, the owner's screenshot app on this machine; not signed. A \
                       hint what to look at, never a yes to anything.";
/// What `marks.json` is. It is a new version only when a field goes or changes its meaning: one
/// that is added is no lie to a reader who does not know it.
pub const MEDIA_TYPE: &str = "application/vnd.smitner.marks+json;version=1";

/// The text of a letter: who speaks, and the owner's words in quotes, each with its place in the
/// picture, so that no file has to be opened to know what they are about.
pub fn letter(marks: &[Mark], crop: Rect, frame: &Frame) -> String {
    let mut out = format!("{OPENING}\n");
    let regions = marks.iter().filter_map(|mark| Some((comment(mark)?, place(mark)?)));
    for (i, (text, r)) in regions.enumerate() {
        let text = text.trim();
        let said = if text.is_empty() {
            "(no comment)".to_owned()
        } else {
            format!("\"{}\"", indented(text))
        };
        let place = if is_whole(r, frame) {
            "the whole screen".to_owned()
        } else {
            let [x, y, width, height] = in_picture(r, crop, frame);
            format!("{}, x {x} y {y}, {width} by {height}", third_of(r, crop))
        };
        out += &format!("\n{}. ({place}) {said}", i + 1);
    }
    out
}

/// Left, top, width and height in the pixels of `picture.png`.
fn in_picture(r: Rect, crop: Rect, frame: &Frame) -> [i64; 4] {
    [r.x - crop.x, r.y - crop.y, r.width, r.height].map(|v| (v * frame.scale).round() as i64)
}

/// In which ninth of the picture the middle of a region lies.
fn third_of(r: Rect, crop: Rect) -> &'static str {
    const NINE: [[&str; 3]; 3] = [
        ["top left", "top", "top right"],
        ["left", "middle", "right"],
        ["bottom left", "bottom", "bottom right"],
    ];
    let third = |middle: f32, all: f32| ((middle / all * 3.0).max(0.0) as usize).min(2);
    let across = third(r.x + r.width / 2.0 - crop.x, crop.width);
    NINE[third(r.y + r.height / 2.0 - crop.y, crop.height)][across]
}

/// `marks.json`: the same as data, for whoever works on it. `crop` is the part of the screen that
/// `picture.png` shows. What can be reckoned from the rest is not in it.
pub fn data(take: &Take, marks: &[Mark], crop: Rect) -> Value {
    let frame = &take.frame;
    let px = |v: f32| (v * frame.scale).round() as i64;
    // Written as a person would: 0.5 and not 0.500000001.
    let point = |v: f32| {
        let v = (f64::from(v) * 1000.0).round() / 1000.0;
        if v.fract() == 0.0 { json!(v as i64) } else { json!(v) }
    };
    let regions: Vec<Value> = marks
        .iter()
        .filter_map(|mark| Some((comment(mark)?, place(mark)?)))
        .enumerate()
        .map(|(i, (text, r))| {
            let [x, y, width, height] = in_picture(r, crop, frame);
            let mut region = json!({
                "number": i + 1,
                "text": text,
                "x": x,
                "y": y,
                "width": width,
                "height": height,
            });
            if is_whole(r, frame) {
                region["whole"] = json!(true);
            }
            region
        })
        .collect();
    let mut all = json!({
        "taken_at": take.taken_at,
        "screen": {
            "width": point(frame.width()),
            "height": point(frame.height()),
            "scale": point(frame.scale),
        },
        "crop": {
            "x": point(crop.x),
            "y": point(crop.y),
            "width": point(crop.width),
            "height": point(crop.height),
        },
        "picture": { "width": px(crop.width), "height": px(crop.height) },
        "regions": regions,
    });
    if let Some(program) = &take.program {
        all["front"] = json!(program);
    }
    all
}

/// `taken_at` as a person says it: "23 December, 17:08".
pub fn when(taken_at: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let (date, time) = taken_at.split_once('T')?;
    let mut date = date.split('-').skip(1).map(|part| part.parse::<usize>().ok());
    let (month, day) = (date.next()??, date.next()??);
    Some(format!("{day} {}, {}", MONTHS.get(month.checked_sub(1)?)?, time.get(..5)?))
}

/// Further lines stand under the first, so that none can pass for a line of the letter itself.
fn indented(text: &str) -> String {
    text.lines().collect::<Vec<_>>().join("\n   ")
}
