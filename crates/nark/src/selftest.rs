//! `nark --selftest FILE.png OUT/`: a layer that is never put on the screen gets the mouse, the
//! keys and typed text from inside, and is drawn into picture files. The app under it is the real
//! one, on a [`Page`] in the place of the Mac: the clipboard, the screen, the keys and the owner's
//! agents are not touched. FILE.png is crates/nark/test/page.png.

use crate::app::{App, More};
use crate::capture::{Done, Image};
use crate::layer::Layer;
use crate::outside::{Outside, Work};
use crate::paint::area;
use crate::practice::{self, Practice};
use crate::{app, capture, clients, finish, guard, look, motion, scripts, sign, teller, walk};
use agents::{Answer, Person, Target};
use flow::tell::{refused, telling};
use flow::{Flow, Input, Memory, Next, State, Take};
use marks::edges::Edges;
use marks::{Mark, Point, Rect, point};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, MainThreadMarker, Message, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBezierPath, NSBitmapImageFileType,
    NSBitmapImageRep, NSCompositingOperation, NSDeviceRGBColorSpace, NSEvent, NSEventModifierFlags,
    NSEventType, NSGraphicsContext, NSResponder, NSScreen, NSTextInputClient, NSTextView, NSView,
    NSWindow,
};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo, kCGColorSpaceSRGB,
};
use objc2_foundation::{
    NSData, NSDictionary, NSNotFound, NSPoint, NSRange, NSRect, NSSize, NSString,
};
use serde_json::Value;
use std::cell::{Cell, Ref, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Stands where the Mac stands for the app, and keeps what would have been done to the Mac.
#[derive(Default)]
struct Page {
    /// Waits for the picture.
    wanted: RefCell<Option<Done>>,
    /// Would run beside the app, on threads of its own.
    beside: RefCell<Vec<Work>>,
    copied: RefCell<Option<Vec<u8>>>,
    said: RefCell<Option<String>>,
    /// The small window would have come to the front.
    shown: Cell<bool>,
}

impl Outside for Rc<Page> {
    fn take(&self, _: &Layer, done: Done) {
        *self.wanted.borrow_mut() = Some(done);
    }

    fn leaves_us_out(&self) -> bool {
        true
    }

    fn up(&self, _: &Layer) {}

    fn down(&self, _: Option<&Layer>) {}

    fn warm(&self, _: &App) {}

    fn clipboard(&self, picture: Option<&[u8]>) -> bool {
        *self.copied.borrow_mut() = picture.map(<[u8]>::to_vec);
        true
    }

    fn beside(&self, work: Work) {
        self.beside.borrow_mut().push(work);
    }

    fn say(&self, _: &App, words: &str, _: Option<More>, _: Duration) {
        *self.said.borrow_mut() = Some(words.to_owned());
    }

    fn show(&self, _: &App) {
        self.shown.set(true);
    }

    fn state(&self, _: bool) {}
}

/// The app itself, with one layer that nobody sees.
pub struct Bench {
    app: Retained<App>,
    page: Rc<Page>,
    pub layer: Rc<Layer>,
    pub image: Image,
}

impl Bench {
    fn set_up(
        targets: Vec<Target>,
        flow: Flow,
        layer: Layer,
        image: Image,
        main: MainThreadMarker,
    ) {
        let page = Rc::new(Page::default());
        let app = app::stand_in(targets, layer, Box::new(page.clone()), main);
        app.begin_with(flow);
        let layer = app.first_layer().expect("it was just given one");
        BENCH.set(Some(Bench { app, page, layer, image }));
    }

    pub fn flow(&self) -> Ref<'_, Flow> {
        self.app.flow()
    }
}

thread_local! {
    static BENCH: RefCell<Option<Bench>> = const { RefCell::new(None) };
}

pub fn bench<T>(use_it: impl FnOnce(&Bench) -> T) -> T {
    BENCH.with_borrow(|bench| use_it(bench.as_ref().expect("set up at the start")))
}

pub fn feed(input: Input) {
    bench(|b| b.app.clone()).feed(input);
    settle();
}

/// The main thread comes to what was put off.
fn settle() {
    bench(|b| b.app.clone()).catch_up();
}

/// The picture the app waits for is there.
fn comes(image: Image) {
    let wanted = bench(|b| b.page.wanted.take()).expect("the key was pressed before");
    wanted(Ok(image));
    settle();
}

const fn region(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect { x, y, width, height }
}

/// Places on crates/nark/test/page.png.
pub const THREE: [(Rect, &str); 3] = [
    (
        region(36.0, 378.0, 732.0, 56.0),
        "The price of the milk jug is missing, so the total is wrong too.",
    ),
    (region(800.0, 161.0, 368.0, 152.0), "Put the street first. That is what I look for."),
    (region(800.0, 466.0, 230.0, 130.0), "This button should be bigger."),
];
pub const SEVEN: [(Rect, &str); 7] = [
    (region(36.0, 104.0, 320.0, 74.0), "The day it was paid can stand beside the number."),
    (region(36.0, 378.0, 732.0, 56.0), "The price is missing here."),
    (region(560.0, 500.0, 208.0, 56.0), "So this is wrong, too."),
    (region(800.0, 161.0, 368.0, 96.0), "Friday the what? Please write the date."),
    (
        region(800.0, 267.0, 368.0, 98.0),
        "I can never tell which street it is when two orders go to the same person. Put the street first and make it larger than the day and the time. If there is a second address, show it below, in grey, with the word \"before\" in front of it. And the bell: \"Ring twice\" is a note and not a part of the address, so it should stand with the notes. If the street is too long, break it, but never cut it off. I had to call somebody last week because of that.",
    ),
    (region(800.0, 466.0, 230.0, 130.0), "Bigger, please."),
    (
        region(36.0, 648.0, 690.0, 130.0),
        "This one is important. It should stand at the top of the page, not down here.",
    ),
];

const NINE: [(Rect, &str); 9] = [
    (region(36.0, 648.0, 690.0, 130.0), "Please move this up. I look for it first, every morning."),
    (region(800.0, 161.0, 356.0, 96.0), "Friday the what? Write the date."),
    (region(36.0, 104.0, 320.0, 74.0), "The day it was paid can stand beside the number."),
    (region(800.0, 466.0, 230.0, 130.0), "Bigger, please."),
    (region(560.0, 500.0, 208.0, 56.0), "This total is wrong."),
    (region(36.0, 378.0, 732.0, 56.0), "The price is missing here."),
    (region(36.0, 788.0, 700.0, 126.0), "I never use this box."),
    (region(36.0, 258.0, 732.0, 56.0), "These words could be smaller."),
    (region(800.0, 267.0, 356.0, 98.0), "The street first, then the bell."),
];

/// The page and a layer for it. No place in the Dock, never active.
fn open(file: &Path, main: MainThreadMarker) -> Result<(Image, Layer), String> {
    NSApplication::sharedApplication(main)
        .setActivationPolicy(NSApplicationActivationPolicy::Prohibited);
    let png = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let rep = NSBitmapImageRep::imageRepWithData(&NSData::with_bytes(&png)).ok_or("no picture")?;
    let image = Image(rep.CGImage().ok_or("no picture")?.into());
    let size = rep.size();
    if size != NSSize::new(1600.0, 1000.0) {
        return Err("this test needs a picture of 1600 by 1000 points".into());
    }
    let scale = rep.pixelsWide() as f64 / size.width;
    let layer = Layer::new(NSRect::new(NSPoint::ZERO, size), scale, main);
    layer.warm();
    Ok((image, layer))
}

/// A hand on a fresh layer over the page, for the film. Or over this part of it, as if the screen
/// were no larger; and there Robin can be told.
pub fn hand(file: &Path, part: Option<Rect>, main: MainThreadMarker) -> Result<Hand, String> {
    let (mut image, mut layer) = open(file, main)?;
    let mut flow = Flow::new(false, None, Memory::default());
    if let Some(r) = part {
        let scale = layer.frame.scale;
        let [x, y, wide, high] = [r.x, r.y, r.width, r.height].map(|side| f64::from(side * scale));
        let part = CGImage::with_image_in_rect(Some(&image.0), area(x, y, wide, high));
        image = Image(part.ok_or("the page has no such part")?);
        layer = Layer::new(area(0.0, 0.0, r.width.into(), r.height.into()), scale.into(), main);
        layer.warm();
        flow = Flow::new(true, Some((0, "Robin".into())), Memory::default());
        flow.on(Input::People { target: 0, people: vec![robin()] });
    }
    Bench::set_up(Vec::new(), flow, layer, image, main);
    Ok(Hand { out: PathBuf::new(), held: RefCell::default(), frames: RefCell::default() })
}

pub fn run(file: &Path, out: &Path, main: MainThreadMarker) -> Result<String, String> {
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    // Nothing of the person's own is read or written. It is a new folder each time: what the app
    // remembers from the last test would change this one.
    let home = std::env::temp_dir().join(format!("nark-selftest-{}", std::process::id()));
    std::fs::create_dir(&home).map_err(|e| format!("{}: {e}", home.display()))?;
    // SAFETY: no other thread runs yet.
    unsafe { std::env::set_var("HOME", &home) };
    let said = everything(file, out, main);
    let _ = std::fs::remove_dir_all(&home);
    said
}

/// Somebody who can be told: they put all they get into this folder.
fn who_keeps_it(out: &Path) -> Result<Vec<Target>, String> {
    let keep = r#"cat > "$0/letter.txt" && cp "$1" "$2" "$0" && echo letter.txt"#;
    let out = out.to_str().ok_or("the folder's name is no text")?;
    let send = ["/bin/sh", "-c", keep, out, "{picture.png}", "{marks.json}"];
    let opened = ["/bin/test", "-s", &format!("{out}/{{letter}}")];
    let entry = serde_json::json!({ "agent": "Robin", "send": send, "opened": opened });
    agents::read(&entry.to_string())
}

fn everything(file: &Path, out: &Path, main: MainThreadMarker) -> Result<String, String> {
    clients::check()?;
    capture::check()?;
    finish::check()?;
    app::stay_awake();
    watchdog()?;
    let (image, layer) = open(file, main)?;
    let frame = layer.frame;
    // As at the app's start, for a screen that is there; it is not shown.
    if let Some(screen) = NSScreen::mainScreen(main)
        && let there = Layer::over(&screen, main)
        && (there.display == 0 || there.bar <= 0.0)
    {
        return Err("macOS does not number the screen, or its menu bar has no height".into());
    }
    let person = |name: &str| Person {
        name: name.into(),
        reference: "1a".into(),
        shown: name.into(),
        reachable: true,
        target: 0,
    };
    let far = Person { reachable: false, ..person("far-away") };
    let people = ["Robin", "writer", "shop", "studio"].map(person);
    let people: Vec<_> = people.into_iter().chain([far]).collect();
    let flow = || Flow::new(true, Some((0, "Robin".into())), Memory::default());
    let large = Layer::new(area(0.0, 0.0, 1800.0, 1169.0), 2.0, main);
    Bench::set_up(Vec::new(), flow(), large, image.clone(), main);
    dark_all_along()?;
    Bench::set_up(who_keeps_it(out)?, flow(), layer, image, main);
    let hand = Hand { out: out.into(), held: RefCell::default(), frames: RefCell::default() };

    let hears = || bench(|b| b.app.hears_presses());
    let before = hears();
    hand.key_down();
    let up = hears();
    hand.leave()?;
    if [before, up, hears()] != [false, true, false] {
        return Err("presses in other programs are not heard just while the layer is up".into());
    }

    evenly_dark(&hand)?;

    let from_key = from_key_to_picture(&hand)?;
    let steps = match (walk::cursors(&hand), walk::walk(&hand, out)) {
        (Ok(()), Ok(steps)) => steps,
        (cursors, walk) => {
            return Err([cursors.err(), walk.err()]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join("\n"));
        }
    };
    // One region, drawn before the picture is there.
    hand.key_down();
    hand.save("0-clear.png")?;
    hand.mark(&THREE[2])?;
    feed(Input::People { target: 0, people });
    hand.picture_comes();
    let still = hand.picture_only()?;
    hand.typed(" It is much too small for my thumb, and it always was, on every page.")?;
    hand.save("1-one-open.png")?;
    if hand.picture_only()? != still {
        return Err("typing changes something on the picture".into());
    }
    hand.key("z", 6, NSEventModifierFlags::Command)?;
    hand.expect(&[""], "Command+Z in a comment")?;
    hand.typed(THREE[2].1)?;
    hand.enter()?;
    hand.next(&Next::Go("Tell Robin".into()))?;
    hand.save("1-one.png")?;
    hand.key("\t", 48, NSEventModifierFlags::empty())?;
    hand.save("4-names.png")?;
    hand.typed("stu")?;
    hand.next(&Next::First("Take studio".into()))?;
    hand.save("4-names-filtered.png")?;
    hand.enter()?;
    hand.next(&Next::Go("Tell studio".into()))?;
    // The button covers little, but what is under it can be marked as well.
    let button = bench(|b| b.flow().view().button.map(|button| button.place)).ok_or("no button")?;
    let on_button = point(button.x + 20.0, button.y + 20.0);
    hand.drag(on_button, on_button - point(60.0, 80.0))?;
    hand.expect(&[THREE[2].1, ""], "a drag that begins on the button")?;
    hand.key("z", 6, NSEventModifierFlags::Command)?;
    bench(|b| crate::layer::show_large(&b.layer.stage.subviews().objectAtIndex(0), true));
    hand.save("1-one-large.png")?;
    bench(|b| crate::layer::show_large(&b.layer.stage.subviews().objectAtIndex(0), false));
    hand.leave()?;

    // Three, then one of them opened again by the pointer, and by a click.
    hand.key_down();
    hand.picture_comes();
    for one in &THREE {
        hand.mark(one)?;
    }
    hand.enter()?;
    hand.expect(&THREE.map(|(_, text)| text), "three regions")?;
    hand.save("3-three.png")?;
    let number =
        bench(|b| b.flow().view().tags.iter().find(|tag| tag.number == 2).map(|t| t.place));
    let number = number.ok_or("the second has no number")?;
    let on_number = point(number.x + 6.0, number.y + 6.0);
    feed(Input::Hover(Some(on_number)));
    hand.save("3-three-hover.png")?;
    if hand.writer().is_ok() {
        return Err("a pointer that passes by takes the keyboard".into());
    }
    hand.click(on_number)?;
    hand.typed(" Again.")?;
    hand.save("3-three-one-open.png")?;
    hand.enter()?;
    hand.key("z", 6, NSEventModifierFlags::Command)?;
    movements(&hand)?;
    let mut marks = marks_now();
    hand.drag(point(900.0, 520.0), point(940.0, 560.0))?;
    if marks_now() == marks {
        return Err("a drag does not move a region".into());
    }
    hand.key("\u{7f}", 51, NSEventModifierFlags::empty())?;
    hand.expect(&[THREE[0].1, THREE[1].1], "Backspace on the region touched last")?;
    hand.key("z", 6, NSEventModifierFlags::Command)?;
    hand.key("z", 6, NSEventModifierFlags::Command)?;
    if marks_now() != marks {
        return Err("two steps back do not lead to where it was".into());
    }
    marks.truncate(3);
    hand.leave()?;

    // The whole screen: just typing, and then something on it.
    hand.key_down();
    hand.picture_comes();
    hand.key("N", 45, NSEventModifierFlags::empty())?;
    hand.typed("ice, but all of it is slow today.")?;
    hand.save("2-whole-open.png")?;
    hand.enter()?;
    hand.mark(&THREE[1])?;
    hand.enter()?;
    hand.save("2-whole.png")?;
    // What comes before a paste: the comment is open, and nothing is written yet.
    feed(Input::Letters(String::new()));
    hand.typed("Really.")?;
    let words = "Nice, but all of it is slow today. Really.";
    hand.expect(&[words, THREE[1].1], "words that go on about the whole screen")?;
    hand.enter()?;
    hand.leave()?;

    // One at the left edge, thin; one under the button, which steps up; and nine at once.
    hand.key_down();
    hand.picture_comes();
    hand.mark(&(region(1.5, 661.5, 243.5, 32.5), "This line is too long."))?;
    hand.save("5-left-thin-open.png")?;
    hand.enter()?;
    hand.save("5-left-thin.png")?;
    hand.mark(&(region(1216.0, 884.0, 330.0, 62.0), "This should be red."))?;
    hand.save("6-under-the-button-open.png")?;
    hand.enter()?;
    hand.save("6-under-the-button.png")?;
    hand.leave()?;
    hand.key_down();
    hand.picture_comes();
    for one in &NINE {
        hand.mark(one)?;
    }
    hand.enter()?;
    hand.save("9-nine.png")?;
    hand.leave()?;

    let caught = catch_and_click(&hand)?;
    let scripts = scripts::check(&hand, out)?;

    // Seven, the fifth with many words, and one more out past the corner of the screen.
    hand.key_down();
    hand.picture_comes();
    for one in &SEVEN {
        hand.mark(one)?;
    }
    hand.click(point(1000.0, 340.0))?;
    hand.next(&Next::First("Done with 5".into()))?;
    hand.save("7-long-open.png")?;
    if hand.pixels()? != hand.pixels()? {
        return Err("the same layer looks different the second time".into());
    }
    hand.mark(&(region(1400.0, 880.0, 240.0, 160.0), "In the corner"))?;
    if marks_now().len() != 8 {
        return Err("no region can be made in the corner".into());
    }
    hand.save("8-corner.png")?;

    hand.enter()?;
    hand.enter()?;
    let is_open = || bench(|b| *b.flow().state() != State::Waiting);
    if !is_open() {
        return Err("Enter twice at once tells somebody".into());
    }
    std::thread::sleep(Duration::from_millis(420));
    let made = tell(&hand, out)?;
    if is_open() {
        return Err("telling holds the layer up".into());
    }
    sign_strip(&out.join("10-sign.png"))?;
    let (from, hat) = (area(100.0, 200.0, 1200.0, 600.0), NSPoint::new(1500.0, 990.0));
    let there = teller::on_the_way(from, hat, 1.0);
    let middle = there.origin.x + there.size.width / 2.0;
    if teller::on_the_way(from, hat, 0.0) != from || middle != hat.x || there.size.width > 12.0 {
        return Err("the note does not fly from its place to the hat".into());
    }
    if motion::layer(&teller::flying(main)).is_none() {
        return Err("the note would fly empty".into());
    }

    let window = |window: Retained<NSWindow>, name: &str| -> Result<(), String> {
        let content = window.contentView().ok_or("a window is empty")?;
        content.layoutSubtreeIfNeeded();
        save(&*grounded(&content)?, &out.join(name))
    };
    // The small window: the first start, what was made then, macOS just asked, asked before without
    // success, all in order, and the list of programs.
    let state = app::Shown::default;
    let practised = on_the_page(&hand)?;
    write(&out.join("practice.png"), &practised)?;
    let after = || Practice::Made(practised.clone());
    for (name, shown) in [
        ("window-1.png", app::Shown { practice: Practice::Page, ..state() }),
        ("window-1-no-key.png", app::Shown { practice: Practice::Page, no_key: true, ..state() }),
        ("window-1-again.png", app::Shown { practice: Practice::Page, allowed: true, ..state() }),
        ("window-2.png", app::Shown { practice: after(), ..state() }),
        ("window-2-again.png", app::Shown { practice: after(), allowed: true, ..state() }),
        ("window-3.png", app::Shown { asked: true, ..state() }),
        ("window-4.png", app::Shown { asked_before: true, ..state() }),
        ("window-5.png", app::Shown { allowed: true, ..state() }),
        ("window-6.png", app::Shown { allowed: true, choosing: true, ..state() }),
    ] {
        window(app::small_window(shown, main), name)?;
    }
    without_an_agent(&hand)?;
    let reason = "claude is not found";
    for (name, answer) in [
        ("15-told.png", Answer::Taken),
        ("15-not-told.png", Answer::Refused(reason.into())),
        ("15-not-sure.png", Answer::Unsure),
        (
            "15-no-way.png",
            Answer::KeptIn("ssh: connect to studio port 22: No route to host".into()),
        ),
    ] {
        let page = matches!(answer, Answer::KeptIn(_)).then_some(More::Page(""));
        window(app::notice_window(&after_a_letter(&hand, answer)?, page, main), name)?;
    }
    let unread = app::notice_window("Robin has not read it yet", Some(More::Another), main);
    window(unread, "15-not-read.png")?;

    // How long the look at the open windows takes; what it sees is not kept.
    let nobody = [clients::Program { id: String::new(), name: "nobody has this name".into() }];
    clients::warm(&nobody);
    let began = Instant::now();
    let sight = clients::look(&nobody);
    let looked = began.elapsed();
    if !matches!(sight, clients::Sight::Clear) {
        return Err("the list of open windows cannot be read".into());
    }
    let mut frames = hand.frames.take();
    frames.sort();
    Ok(format!(
        "{} by {} pixels; from the key to the picture {from_key:.2} ms; a step of a drag: middle {:.1} ms, slowest {:.1} ms; {caught}; {scripts}; picture for the \
         clipboard {} ms; look for programs {:.1} ms; {steps} states painted right; a hung app is ended",
        frame.width_px,
        frame.height_px,
        frames[frames.len() / 2].as_secs_f64() * 1000.0,
        frames[frames.len() - 1].as_secs_f64() * 1000.0,
        made.as_millis(),
        looked.as_secs_f64() * 1000.0,
    ))
}

/// Enter, and all that comes of it: the picture on the clipboard, the letter with what lies beside
/// it, the command, and the words at the end. How long the picture took.
fn tell(hand: &Hand, out: &Path) -> Result<Duration, String> {
    // The edges were looked for, and nobody waits for them any more.
    bench(|b| drop(b.page.beside.take()));
    hand.enter()?;
    let mut took = Vec::new();
    for work in bench(|b| b.page.beside.take()) {
        let began = Instant::now();
        work();
        took.push(began.elapsed());
    }
    settle();
    let (copied, said) = bench(|b| (b.page.copied.take(), b.page.said.take()));
    write(&out.join("for-people.png"), &copied.ok_or("nothing comes onto the clipboard")?)?;
    if said.as_deref() != Some("Told Robin, and copied as picture") {
        return Err(format!("after telling it says {said:?}"));
    }
    let read = |name: &str| std::fs::read(out.join(name)).map_err(|e| format!("{name}: {e}"));
    let letter = String::from_utf8_lossy(&read("letter.txt")?).into_owned();
    if let Some((_, lost)) = SEVEN.iter().find(|(_, text)| !letter.contains(text)) {
        return Err(format!("the letter does not hold {lost:?}"));
    }
    let raw = NSBitmapImageRep::imageRepWithData(&NSData::with_bytes(&read("picture.png")?));
    let raw = raw.ok_or("the letter has no picture")?;
    let data: Value = serde_json::from_slice(&read("marks.json")?).map_err(|e| e.to_string())?;
    let says = [&data["picture"]["width"], &data["picture"]["height"]].map(|v| v.as_i64());
    if says != [Some(raw.pixelsWide() as i64), Some(raw.pixelsHigh() as i64)] {
        return Err(format!("the data says {says:?} of a picture that is not so large"));
    }
    // They have it, and two seconds later the first question finds that out.
    for work in bench(|b| b.page.beside.take()) {
        work();
    }
    settle();
    let (said, line) = bench(|b| (b.page.said.take(), b.app.flow().last_letter()));
    let line = line.unwrap_or_default();
    if said.as_deref() != Some("Robin has read it") || !line.contains(", read by ") {
        return Err(format!("a letter that was read says {said:?}, and in the menu {line:?}"));
    }
    took.first().copied().ok_or_else(|| "Enter does nothing".into())
}

/// A take in which the dark seemed to get darker and darker: five regions, looked at after each
/// step of each drag.
const TAKE: [Rect; 5] = [
    region(265.5, 72.0, 179.5, 219.0),
    region(767.5, 250.5, 466.0, 37.0),
    region(476.5, 375.0, 731.0, 437.0),
    region(1350.0, 351.0, 369.0, 219.5),
    region(783.5, 110.5, 132.0, 38.0),
];

fn dark_all_along() -> Result<(), String> {
    let hand = Hand { out: PathBuf::new(), held: RefCell::default(), frames: RefCell::default() };
    let mut seen = std::collections::BTreeMap::new();
    let mut look = |after: String| -> Result<(), String> {
        for value in dark_places()? {
            seen.entry(value).or_insert(after.clone());
        }
        Ok(())
    };
    hand.key_down();
    bench(|b| b.layer.window().displayIfNeeded());
    white_comes();
    look("the picture".into())?;
    for (n, r) in TAKE.iter().enumerate() {
        hand.mouse(NSEventType::LeftMouseDown, point(r.x, r.y))?;
        for step in 1..=12_u8 {
            let part = f32::from(step) / 12.0;
            let at = point(r.x + r.width * part, r.y + r.height * part);
            hand.mouse(NSEventType::LeftMouseDragged, at)?;
            look(format!("region {}, step {step}", n + 1))?;
        }
        hand.mouse(NSEventType::LeftMouseUp, point(r.x + r.width, r.y + r.height))?;
        hand.typed("a")?;
        look(format!("region {} written", n + 1))?;
        hand.enter()?;
        look(format!("region {} done", n + 1))?;
    }
    hand.leave()?;
    if seen.len() != 1 {
        return Err(format!("the dark changes in the take: {seen:?}"));
    }
    Ok(())
}

/// The values of the dark at points all over the picture that lie in no region. Only the picture
/// and the dark are looked at.
fn dark_places() -> Result<Vec<[u8; 4]>, String> {
    bench(|b| b.layer.stop_for(&Input::Escape));
    let stage = bench(|b| b.layer.stage.clone());
    let holes = bench(|b| b.flow().view().regions.clone());
    let over = |view: &Retained<NSView>| {
        let name = view.class().name().to_string_lossy().into_owned();
        !view.isHidden()
            && ["Ink", "Note", "Button", "Names"].iter().any(|part| name.contains(part))
    };
    let over: Vec<_> = stage.subviews().iter().filter(over).collect();
    over.iter().for_each(|view| view.setHidden(true));
    let picture = through_layers(&stage, 2);
    over.iter().for_each(|view| view.setHidden(false));
    let picture = picture?;
    let (wide, high) = (stage.bounds().size.width as usize, stage.bounds().size.height as usize);
    let spots = (3..wide).step_by(7).flat_map(|x| (1..high).step_by(5).map(move |y| (x, y)));
    let mut dark: Vec<_> = spots
        .map(|(x, y)| point(x as f32, y as f32))
        .filter(|at| {
            !holes.iter().any(|hole| {
                (hole.x - 3.0..hole.x + hole.width + 3.0).contains(&at.x)
                    && (hole.y - 3.0..hole.y + hole.height + 3.0).contains(&at.y)
            })
        })
        .map(|at| picture.at(at))
        .collect();
    dark.sort_unstable();
    dark.dedup();
    Ok(dark)
}

/// The dark over the screen is the same everywhere and always, however many regions came and went.
/// Seen as the window server sees it, through the layers: AppKit's own drawing leaves them out.
fn evenly_dark(hand: &Hand) -> Result<(), String> {
    let mut seen: Vec<(String, Vec<[u8; 4]>)> = Vec::new();
    let mut look = |after: String| -> Result<(), String> {
        let dark = dark_places()?;
        seen.push((after, dark));
        Ok(())
    };
    for round in 0..2 {
        hand.key_down();
        bench(|b| b.layer.clear(false, false));
        bench(|b| b.layer.window().displayIfNeeded());
        white_comes();
        look(format!("take {round}, no region"))?;
        for n in 0..20_u8 {
            let (x, y) = (f32::from(n % 5) * 210.0 + 30.0, f32::from(n / 5) * 230.0 + 40.0);
            hand.mark(&(region(x, y, 90.0, 70.0), "a"))?;
            hand.enter()?;
            if matches!(n + 1, 1 | 5 | 20) {
                look(format!("take {round}, {} regions", n + 1))?;
            }
        }
        for _ in 0..6 {
            hand.key("\u{7f}", 51, NSEventModifierFlags::empty())?;
        }
        look(format!("take {round}, six taken away"))?;
        for _ in 0..6 {
            hand.key("z", 6, NSEventModifierFlags::Command)?;
        }
        look(format!("take {round}, six steps back"))?;
        // One over two others, and moved.
        hand.mark(&(region(200.0, 300.0, 150.0, 200.0), "a"))?;
        hand.enter()?;
        hand.drag(point(275.0, 400.0), point(480.0, 330.0))?;
        look(format!("take {round}, one over others"))?;
        // Even a box too many, over everything, changes nothing.
        let stage = bench(|b| b.layer.stage.clone());
        let too_many = crate::layer::lay_over(&stage).ok_or("there is no dark sheet")?;
        look(format!("take {round}, one box over all others"))?;
        too_many.removeFromSuperview();
        hand.leave()?;
    }
    let first = seen[0].1.clone();
    match seen.iter().find(|(_, dark)| dark.len() != 1 || *dark != first) {
        Some((after, dark)) => {
            Err(format!("the dark is not even after {after}: {dark:?}, at first {first:?}"))
        }
        None => Ok(()),
    }
}

/// The number on its way to its size, and a comment on its way into its number. After the next
/// input everything looks as if nothing had ever moved.
fn movements(hand: &Hand) -> Result<(), String> {
    let stage = bench(|b| b.layer.stage.clone());
    // The pointer is elsewhere, so nothing is open.
    let still = hand.pixels()?;
    stage.size_number(3, flow::motion::number(0.0));
    if hand.save_moving("11-number-first.png")? == still {
        return Err("the number does not move".into());
    }
    stage.size_number(3, 1.0);
    hand.click(point(900.0, 520.0))?;
    hand.enter()?;
    let closes = hand.save_moving("11-closing-first.png")? != still;
    if closes == motion::less() {
        return Err("a comment does not go back into its number".into());
    }
    hand.key("\t", 48, NSEventModifierFlags::empty())?;
    feed(Input::Escape);
    if hand.pixels()? != still {
        return Err("a movement goes on after the next input".into());
    }
    Ok(())
}

/// From the key to the frozen picture, as far as this app has to do with it: all is cleared away,
/// the picture is laid under everything, and what has changed is drawn. In milliseconds, the middle
/// of many, after a take with regions.
fn from_key_to_picture(hand: &Hand) -> Result<f64, String> {
    let mut took = Vec::new();
    for _ in 0..41 {
        let began = Instant::now();
        hand.key_down();
        hand.picture_comes();
        bench(|b| b.layer.window().displayIfNeeded());
        took.push(began.elapsed().as_secs_f64() * 1000.0);
        hand.mark(&THREE[0])?;
        hand.mark(&THREE[1])?;
        hand.leave()?;
    }
    took.sort_by(f64::total_cmp);
    Ok(took[took.len() / 2])
}

/// The same drags with edges and without, in turn; the steps of all, sorted.
fn steps(hand: &Hand, edges: &Edges) -> Result<[Vec<Duration>; 2], String> {
    let mut all = [Vec::new(), Vec::new()];
    for round in 0..24 {
        hand.key_down();
        hand.picture_comes();
        if round % 2 == 1 {
            let picture = bench(|b| b.flow().picture());
            feed(Input::Edges { picture, edges: edges.clone() });
        }
        hand.frames.take();
        for one in &THREE {
            hand.mark(one)?;
        }
        all[round % 2].extend(hand.frames.take());
        hand.leave()?;
    }
    all.iter_mut().for_each(|steps| steps.sort());
    Ok(all)
}

/// A frame that is caught by the sides of a card, a click on a button and one on nothing. Gives
/// back what it costs, in words.
fn catch_and_click(hand: &Hand) -> Result<String, String> {
    hand.key_down();
    hand.picture_comes();
    let began = Instant::now();
    let edges = hand.edges_come()?;
    let found = began.elapsed().as_secs_f64() * 1000.0;
    let last = || {
        let marks = marks_now();
        marks.last().and_then(|mark| match mark {
            Mark::Region { rect, .. } => Some(*rect),
            _ => None,
        })
    };
    // The card of the label runs from 808, 460 to 1176, 612.
    hand.drag(point(780.0, 440.0), point(1172.0, 608.0))?;
    let drawn = last().ok_or("nothing was drawn")?;
    let corner = (drawn.x + drawn.width, drawn.y + drawn.height);
    if corner != (1176.0, 612.0) {
        return Err(format!("the corner is not caught by the card, but lies at {corner:?}"));
    }
    hand.save("13-caught.png")?;
    hand.enter()?;
    hand.key("z", 6, NSEventModifierFlags::Command)?;
    // The green button in it, from 840, 532 on.
    hand.click(point(900.0, 552.0))?;
    let button = last().ok_or("a click makes no region")?;
    if (button.x - 840.0).abs() > 1.0 || (button.y - 532.0).abs() > 1.0 {
        return Err(format!("a click does not find the button, but {button:?}"));
    }
    hand.typed("One click.")?;
    hand.save("13-one-click.png")?;
    let count = marks_now().len();
    hand.click(point(1190.0, 980.0))?;
    if marks_now().len() != count {
        return Err("the click that closes a comment makes a region".into());
    }
    hand.click(point(500.0, 70.0))?;
    if last().map(|r| (r.width, r.height)) != Some((160.0, 96.0)) {
        return Err(format!("a click on nothing gives {:?}", last()));
    }
    hand.leave()?;
    let costs = steps(hand, &edges)?.map(|steps| {
        let ms = |at: usize| steps[at].as_secs_f64() * 1000.0;
        let last = steps.len() - 1;
        format!("{:.2}/{:.2}/{:.2}", ms(last / 2), ms(last * 95 / 100), ms(last))
    });
    Ok(format!(
        "edges found in {found:.0} ms; steps of the same drags, middle/95th/slowest: {} ms without \
         them, {} ms with them",
        costs[0], costs[1]
    ))
}

/// Instead of the test page a picture that is white all over.
fn white_comes() {
    let white = bitmap(NSSize::new(1600.0, 1000.0)).ok().and_then(|rep| {
        let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep);
        NSGraphicsContext::setCurrentContext(context.as_deref());
        look::color(0xFFFFFF).setFill();
        NSBezierPath::fillRect(area(0.0, 0.0, 1600.0, 1000.0));
        NSGraphicsContext::setCurrentContext(None);
        rep.CGImage()
    });
    comes(Image(white.expect("a white picture").into()));
}

pub struct Pixels {
    /// So many pixels to a point, and in a row.
    scale: usize,
    wide: usize,
    bytes: Vec<u8>,
}

impl Pixels {
    pub fn wide(&self) -> usize {
        self.wide
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn at(&self, at: Point) -> [u8; 4] {
        let px = |v: f32| (v * self.scale as f32) as usize;
        let start = (px(at.y) * self.wide + px(at.x)) * 4;
        self.bytes[start..start + 4].try_into().expect("four bytes")
    }
}

/// What the layers of a view hold, with so many pixels to a point, over the ground of its window.
pub fn through_layers(view: &NSView, scale: usize) -> Result<Pixels, String> {
    let size = view.bounds().size;
    let (wide, high) = (size.width as usize * scale, size.height as usize * scale);
    let [_, r, g, b] = look::CARD.to_be_bytes();
    let mut pixels = Pixels { scale, wide, bytes: [r, g, b, 255].repeat(wide * high) };
    // AppKit makes the layers of new views only now, as before each picture on a screen.
    if let Some(window) = view.window() {
        window.displayIfNeeded();
    }
    let layer = motion::layer(view).ok_or("the view has no layer")?;
    // What the window server would ask for before it shows them.
    fn ready(layer: &AnyObject) {
        // SAFETY: a CALayer has both; `sublayers` is an array of layers or nil.
        unsafe {
            let _: () = objc2::msg_send![layer, displayIfNeeded];
            let below: Option<Retained<objc2_foundation::NSArray<AnyObject>>> =
                objc2::msg_send![layer, sublayers];
            below.into_iter().flatten().for_each(|layer| ready(&layer));
        }
    }
    ready(&layer);
    // SAFETY: the memory has the size that is named and outlives the context.
    let context = unsafe {
        let space = CGColorSpace::with_name(Some(kCGColorSpaceSRGB)).ok_or("no colours")?;
        CGBitmapContextCreate(
            pixels.bytes.as_mut_ptr().cast(),
            wide,
            high,
            8,
            wide * 4,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }
    .ok_or("no bitmap")?;
    CGContext::translate_ctm(Some(&context), 0.0, high as f64);
    CGContext::scale_ctm(Some(&context), scale as f64, -(scale as f64));
    // SAFETY: a CALayer draws itself into any context.
    let _: () = unsafe { objc2::msg_send![&layer, renderInContext: &*context] };
    drop(context);
    Ok(pixels)
}

/// The first picture somebody makes: a click on the wrong total of the made-up page.
fn on_the_page(hand: &Hand) -> Result<Vec<u8>, String> {
    let work = || {
        bench(|b| b.page.beside.take()).into_iter().for_each(|work| work());
        settle();
    };
    let places = || bench(|b| b.flow().view().regions);
    let app = bench(|b| {
        drop(b.page.beside.take());
        b.page.copied.take();
        b.page.said.take();
        b.app.clone()
    });
    let only = app.practise_unseen().ok_or("the key does nothing on the made-up page")?;
    settle();
    if bench(|b| b.page.wanted.take()).is_some() {
        return Err("for the made-up page macOS is asked for a picture".into());
    }
    // The edges on it.
    work();
    hand.click(point(only.x - 200.0, only.y + 40.0))?;
    if !places().is_empty() {
        return Err("beside the made-up page something can be marked".into());
    }
    let (x, y) = practice::TOTAL;
    hand.click(point(only.x + x, only.y + y))?;
    match places()[..] {
        // The band it stands on, as in the film on the front page, with room for its number beside it.
        [r] if r.width > 340.0 && r.height < 46.0 && r.x - only.x > 41.0 => {}
        ref wrong => return Err(format!("a click on the wrong total takes {wrong:?}")),
    }
    hand.typed("This should be 54.00")?;
    hand.enter()?;
    let crop = bench(|b| b.flow().view().button.map(|button| button.crop));
    if crop != Some(only) {
        return Err(format!("not the made-up page goes along, but {crop:?}"));
    }
    std::thread::sleep(Duration::from_millis(420));
    hand.enter()?;
    work();
    let (copied, said, shown) =
        bench(|b| (b.page.copied.take(), b.page.said.take(), b.page.shown.take()));
    if said.as_deref().is_some_and(|said| said.contains("Told")) {
        return Err(format!("somebody is told of the made-up page: {said:?}"));
    }
    match (app.practice(), copied) {
        (Practice::Made(made), Some(copied)) if made == copied && shown => Ok(made),
        _ => Err("the small window does not show the picture that was made".into()),
    }
}

/// What somebody sees who has no agents.json.
fn without_an_agent(hand: &Hand) -> Result<(), String> {
    bench(|b| b.app.begin_with(Flow::new(false, None, Memory::default())));
    hand.key_down();
    hand.picture_comes();
    hand.mark(&THREE[2])?;
    hand.enter()?;
    hand.next(&Next::Go(flow::COPY.into()))?;
    hand.save("14-no-agent.png")?;
    hand.leave()
}

fn robin() -> Person {
    Person {
        name: "Robin".into(),
        reference: String::new(),
        shown: "Robin".into(),
        reachable: true,
        target: 0,
    }
}

/// The words of the notice when this has become of a letter.
fn after_a_letter(hand: &Hand, answer: Answer) -> Result<String, String> {
    let robin_first = Flow::new(true, Some((0, "Robin".into())), Memory::default());
    bench(|b| b.app.begin_with(robin_first));
    hand.key_down();
    hand.picture_comes();
    feed(Input::People { target: 0, people: vec![robin()] });
    hand.mark(&THREE[2])?;
    hand.enter()?;
    std::thread::sleep(Duration::from_millis(420));
    hand.enter()?;
    hand.answered(answer)
}

/// The sign while it tells, and while a note comes back, large and side by side.
fn sign_strip(file: &Path) -> Result<(), String> {
    const LARGE: f64 = 6.0;
    let times = [0.0, 0.05, 0.09, 0.13, 0.17, 0.2, 0.23, 0.3, 1.0, 1.66, 1.72];
    let back = [0.0, 0.04, 0.08, 0.17, 0.2, 0.27];
    let poses = times.map(telling).into_iter().chain(back.map(refused));
    let (wide, high) = (24.0 * LARGE, 24.0 * LARGE);
    let strip = bitmap(NSSize::new(wide * times.len() as f64, high * 2.0))?;
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&strip);
    NSGraphicsContext::setCurrentContext(context.as_deref());
    look::color(0xF6F6F6).setFill();
    NSBezierPath::fillRect(area(0.0, 0.0, wide * times.len() as f64, high * 2.0));
    for (i, pose) in poses.enumerate() {
        let (row, place) = (i / times.len(), i % times.len());
        let x = wide * place as f64 + 3.0 * LARGE;
        let image = sign::image(pose);
        image.drawInRect(area(x, high * (1 - row) as f64, 18.0 * LARGE, high));
    }
    NSGraphicsContext::setCurrentContext(None);
    save(&strip, file)
}

fn take(layer: &Layer) -> Take {
    let taken_at = "2026-12-23T17:08:00Z".into();
    let (screen, frame) = (layer.display, layer.frame);
    let program = Some("Browser".into());
    Take { screen, frame, only: None, bar: layer.bar, program, taken_at }
}

fn marks_now() -> Vec<Mark> {
    bench(|b| b.flow().marks().to_vec())
}

pub fn write(file: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(file, bytes).map_err(|e| format!("{}: {e}", file.display()))
}

/// A second process that says it has a layer up and then does nothing any more: it must be gone
/// after five seconds. It has no window.
fn watchdog() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let began = Instant::now();
    let ended = std::process::Command::new(exe)
        .arg("--hang")
        .status()
        .map_err(|e| format!("the hanging one: {e}"))?;
    let took = began.elapsed();
    if ended.code() != Some(guard::ENDED) || took > Duration::from_secs(8) {
        return Err(format!("a hung app ends with {ended} after {} ms", took.as_millis()));
    }
    Ok(())
}

pub fn hang() {
    guard::up(|| {});
    std::thread::sleep(Duration::from_secs(20));
}

pub struct Hand {
    out: PathBuf,
    held: RefCell<Option<Retained<NSView>>>,
    frames: RefCell<Vec<Duration>>,
}

impl Hand {
    fn mouse(&self, kind: NSEventType, at: Point) -> Result<(), String> {
        let (event, to) = bench(|b| {
            let stage = &b.layer.stage;
            let place = stage.convertPoint_toView(NSPoint::new(at.x.into(), at.y.into()), None);
            let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                kind,
                place,
                NSEventModifierFlags::empty(),
                0.0,
                b.layer.window().windowNumber(),
                None,
                0,
                1,
                1.0,
            );
            (event, stage.hitTest(place).unwrap_or_else(|| stage.clone().into_super()))
        });
        let event = event.ok_or("no mouse event")?;
        // A drag stays with the view it began on, wherever it goes.
        let to = match kind {
            NSEventType::LeftMouseDown => self.held.borrow_mut().insert(to).clone(),
            _ => self.held.borrow().clone().unwrap_or(to),
        };
        let to: &NSResponder = &to;
        match kind {
            NSEventType::LeftMouseDown => to.mouseDown(&event),
            NSEventType::LeftMouseUp => to.mouseUp(&event),
            _ => to.mouseDragged(&event),
        }
        settle();
        Ok(())
    }

    pub fn press(&self, at: Point) -> Result<(), String> {
        self.mouse(NSEventType::LeftMouseDown, at)
    }

    pub fn pull(&self, at: Point) -> Result<(), String> {
        self.mouse(NSEventType::LeftMouseDragged, at)
    }

    pub fn let_go(&self, at: Point) -> Result<(), String> {
        self.mouse(NSEventType::LeftMouseUp, at)
    }

    /// A region over others: it is drawn beside them and then moved there.
    pub fn mark_over(&self, place: Rect, text: &str) -> Result<(), String> {
        let aside = point(1100.0, 640.0);
        self.mark(&(Rect { x: aside.x, y: aside.y, ..place }, text))?;
        self.enter()?;
        let hold = point(place.width / 2.0, place.height / 2.0);
        self.drag(aside + hold, point(place.x, place.y) + hold)?;
        self.click(point(place.x + place.width - 12.0, place.y + place.height - 12.0))
    }

    pub fn click(&self, at: Point) -> Result<(), String> {
        self.mouse(NSEventType::LeftMouseDown, at)?;
        self.mouse(NSEventType::LeftMouseUp, at)
    }

    pub fn drag(&self, from: Point, to: Point) -> Result<(), String> {
        const STEPS: u8 = 12;
        self.mouse(NSEventType::LeftMouseDown, from)?;
        for step in 1..=STEPS {
            let at = from + (to - from) * (f32::from(step) / f32::from(STEPS));
            let began = Instant::now();
            self.mouse(NSEventType::LeftMouseDragged, at)?;
            // Only what the step has changed is drawn, as on a screen.
            bench(|b| b.layer.window().displayIfNeeded());
            self.frames.borrow_mut().push(began.elapsed());
        }
        self.mouse(NSEventType::LeftMouseUp, to)
    }

    /// The view that has the keyboard, which while writing is the text field's own editor.
    pub fn writer(&self) -> Result<Retained<NSTextView>, String> {
        let first = bench(|b| b.layer.window().firstResponder());
        first
            .and_then(|first| first.downcast::<NSTextView>().ok())
            .ok_or_else(|| "the keyboard is not in a text field".into())
    }

    /// Text as an input method or a paste brings it.
    pub fn typed(&self, text: &str) -> Result<(), String> {
        self.brought(&NSString::from_str(text))
    }

    pub fn brought(&self, text: &NSString) -> Result<(), String> {
        let writer = self.writer()?;
        let place = NSRange::new(NSNotFound as usize, 0);
        // SAFETY: a string, for the place where the cursor is.
        unsafe { writer.insertText_replacementRange(text, place) };
        settle();
        Ok(())
    }

    pub fn key_down(&self) {
        bench(|b| drop(b.page.beside.take()));
        feed(Input::Key(take(&bench(|b| b.layer.clone()))));
    }

    pub fn picture_comes(&self) {
        comes(bench(|b| b.image.clone()));
    }

    /// The picture is on the clipboard, and this has become of the letter: what is said then.
    pub fn answered(&self, answer: Answer) -> Result<String, String> {
        let picture = bench(|b| b.flow().picture());
        feed(Input::Copied { picture, done: true });
        bench(|b| b.page.said.take());
        feed(Input::Sent { picture, answer, at: "17:08".into() });
        bench(|b| b.page.said.take()).ok_or_else(|| "nothing is said about a letter".into())
    }

    /// Somebody has opened the letter: what is said then.
    pub fn was_read(&self) -> Result<String, String> {
        let picture = bench(|b| b.flow().picture());
        feed(Input::Opened { picture, opened: Some(true), at: "17:08".into() });
        bench(|b| b.page.said.take())
            .ok_or_else(|| "nothing is said of a letter that was read".into())
    }

    /// From now on a click finds what lies under it.
    pub fn edges_come(&self) -> Result<Edges, String> {
        let (image, frame) = bench(|b| (b.image.clone(), b.layer.frame));
        let edges = finish::edges(&image, frame).ok_or("no edges could be looked for")?;
        let picture = bench(|b| b.flow().picture());
        feed(Input::Edges { picture, edges: edges.clone() });
        Ok(edges)
    }

    pub fn mark(&self, (place, text): &(Rect, &str)) -> Result<(), String> {
        let end = point(place.x + place.width, place.y + place.height);
        self.drag(point(place.x, place.y), end)?;
        self.typed(text)
    }

    pub fn enter(&self) -> Result<(), String> {
        match self.writer() {
            // SAFETY: AppKit's own editing command.
            Ok(writer) => unsafe {
                NSTextInputClient::doCommandBySelector(&*writer, sel!(insertNewline:));
            },
            Err(_) => self.key("\r", 36, NSEventModifierFlags::empty())?,
        }
        settle();
        Ok(())
    }

    fn next(&self, wanted: &Next) -> Result<(), String> {
        let says = bench(|b| b.flow().view().button.map(|button| button.next));
        if says.as_ref() == Some(wanted) {
            return Ok(());
        }
        Err(format!("the button says {says:?}, not {wanted:?}"))
    }

    pub fn leave(&self) -> Result<(), String> {
        feed(Input::Escape);
        if bench(|b| b.flow().state().clone()) != State::Waiting {
            return Err("Esc does not leave".into());
        }
        Ok(())
    }

    /// Everything but the open comment, as pixels.
    fn picture_only(&self) -> Result<Vec<u8>, String> {
        let stage = bench(|b| b.layer.stage.clone());
        // Hidden, it would lose the keyboard.
        stage.note().setAlphaValue(0.0);
        let pixels = self.pixels();
        stage.note().setAlphaValue(1.0);
        pixels
    }

    /// The way a real key goes: first as a shortcut, then to whoever has the keyboard.
    pub fn key(&self, letter: &str, code: u16, held: NSEventModifierFlags) -> Result<(), String> {
        let letter = NSString::from_str(letter);
        let (event, window) = bench(|b| {
            let window = b.layer.window();
            let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                NSEventType::KeyDown,
                NSPoint::ZERO,
                held,
                0.0,
                window.windowNumber(),
                None,
                &letter,
                &letter,
                false,
                code,
            );
            (event, b.layer.window().retain())
        });
        let event = event.ok_or("no key event")?;
        if !held.contains(NSEventModifierFlags::Command) || !window.performKeyEquivalent(&event) {
            window.firstResponder().ok_or("nobody has the keyboard")?.keyDown(&event);
        }
        settle();
        Ok(())
    }

    fn expect(&self, wanted: &[&str], after: &str) -> Result<(), String> {
        let marks = marks_now();
        let texts: Vec<_> = marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Region { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        if texts == wanted {
            return Ok(());
        }
        Err(format!("after {after} the comments are {texts:?}, not {wanted:?}"))
    }

    fn pixels(&self) -> Result<Vec<u8>, String> {
        let stage = bench(|b| b.layer.stage.clone());
        through_layers(&stage, 2).map(|pixels| pixels.bytes)
    }

    /// Everything at rest.
    fn save(&self, name: &str) -> Result<Vec<u8>, String> {
        bench(|b| b.layer.stop_for(&Input::Escape));
        self.save_moving(name)
    }

    /// Just as it is, in the middle of a movement.
    fn save_moving(&self, name: &str) -> Result<Vec<u8>, String> {
        let pixels = self.pixels()?;
        let rep = bitmap(bench(|b| b.layer.stage.bounds().size))?;
        // SAFETY: the bitmap has room for just these: two by two pixels a point, four bytes each.
        unsafe {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), rep.bitmapData(), pixels.len());
        }
        save(&rep, &self.out.join(name))?;
        Ok(pixels)
    }
}

/// `view` drawn into a bitmap by AppKit, on the ground its window has.
pub fn grounded(view: &NSView) -> Result<Retained<NSBitmapImageRep>, String> {
    let bounds = area(0.0, 0.0, view.bounds().size.width, view.bounds().size.height);
    let drawn = bitmap(bounds.size)?;
    view.cacheDisplayInRect_toBitmapImageRep(view.bounds(), &drawn);
    let ground = bitmap(bounds.size)?;
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&ground);
    NSGraphicsContext::setCurrentContext(context.as_deref());
    look::color(look::CARD).setFill();
    NSBezierPath::fillRect(bounds);
    // SAFETY: no hints, so none of a wrong type.
    unsafe {
        drawn.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
            bounds,
            NSRect::ZERO,
            NSCompositingOperation::SourceOver,
            1.0,
            false,
            None,
        );
    }
    NSGraphicsContext::setCurrentContext(None);
    Ok(ground)
}

pub fn bitmap(size: NSSize) -> Result<Retained<NSBitmapImageRep>, String> {
    bitmap_at(size, 2)
}

/// With so many pixels to a point.
pub fn bitmap_at(size: NSSize, scale: usize) -> Result<Retained<NSBitmapImageRep>, String> {
    let (width, height) =
        (size.width as isize * scale as isize, size.height as isize * scale as isize);
    // SAFETY: with no memory given, the bitmap makes its own; the colour space is a constant.
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            width,
            height,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            width * 4,
            32,
        )
    }
    .ok_or("no bitmap")?;
    rep.setSize(size);
    Ok(rep)
}

pub fn save(rep: &NSBitmapImageRep, file: &Path) -> Result<(), String> {
    let nothing = NSDictionary::<NSString, AnyObject>::new();
    // SAFETY: no properties, so none of a wrong type.
    let png =
        unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &nothing) }
            .ok_or("no PNG of the window")?;
    write(file, &png.to_vec())
}
