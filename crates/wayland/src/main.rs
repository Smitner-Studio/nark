//! `nark-linux`: what a key of the desk is bound to. It takes a picture of the screen, puts Nark's
//! layer over it for a hand to work, and at the end the one picture with the comments beside it is
//! on the clipboard, and a notice of the desk says so. If ~/.config/nark/agents.json names an agent,
//! that one is told as well, the notice says that, and once more when the letter was read;
//! docs/tell-an-agent.md says what stands in that file. Where the desk has no layers it is an ordinary
//! window that fills the screen; `--window` asks for that everywhere. Started once more while it is up,
//! it goes, and where words would go with it, it asks first.
//!
//! What was marked is on the clipboard as soon as the mouse is let go, and stays there if the person goes
//! away then; a word written to it, and the picture at the end takes its place.
//!
//! `--keep FOLDER` puts a file of each picture there as well.
//!
//! The exit code is 0 then, 1 if the person went away before the end, and 2 if something could
//! not be done, with a sentence that says what, here and as a notice.
//!
//! The other ways are for trying it. `nark-linux FILE.png SCALE --out OUT.png [--window]` takes
//! FILE.png for the screen, SCALE says how many of its pixels make a point, and it writes OUT.png,
//! and the same as data into OUT.json. `nark-linux FILE.png SCALE [--shown]` is a still, for a
//! photograph: a hand has drawn three regions, and the comment of the second is being written, or,
//! with `--shown`, only shown by the pointer. It hears nothing and stays until it is ended from
//! outside.

mod brush;
mod clipboard;
mod desk;
mod door;
mod field;
mod keep;
mod layer;
mod learning;
mod letters;
mod moves;
mod never;
mod notice;
mod post;
mod screen;
mod spans;
mod stage;

use brush::area;
use clipboard::{Ahead, Bare};
use desk::Desk;
use door::Knocks;
use flow::{Flow, Input, Memory, Take};
use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
use gpui::{
    App, Bounds, Entity, QuitMode, TitlebarOptions, Window, WindowBackgroundAppearance,
    WindowBounds, WindowKind, WindowOptions, prelude::*, px, size,
};
use keep::Keep;
use letters::System;
use marks::{Frame, Origin, Picture, Rect, point};
use post::{Post, Ready};
use screen::{Asked, NO_ANSWER, Seen};
use serde_json::Value;
use stage::{Before, End, Ends, Made, Sight, Stage, begin};
use std::borrow::Cow;
use std::cell::RefCell;
use std::env::args;
use std::path::Path;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

/// GPUI tells the desk what has changed while its loop turns. If it ended with the window, the desk would
/// hear that the window is gone only at the end of the program, and that may wait for an agent.
const ONE_MORE_TURN: Duration = Duration::from_millis(10);

const USAGE: &str = "nark-linux [--window] [--keep FOLDER] | --programs | --version | \
    FILE.png SCALE [--shown | --out OUT.png [--window]]";

/// Places on crates/nark/test/page.png, and the words, as in the self-test of the Mac.
const THREE: [(Rect, &str); 3] = [
    (
        area(36.0, 378.0, 732.0, 56.0),
        "The price of the milk jug is missing, so the total is wrong too.",
    ),
    (area(800.0, 161.0, 368.0, 152.0), "Put the street first. That is what I look for."),
    (area(800.0, 466.0, 230.0, 130.0), "This button should be bigger."),
];

fn main() -> ExitCode {
    let args: Vec<String> = args().skip(1).collect();
    let done = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => whole(false, None),
        ["--window"] => whole(true, None),
        ["--keep", folder] => Keep::into(folder).and_then(|keep| whole(false, Some(keep))),
        ["--window", "--keep", folder] => {
            Keep::into(folder).and_then(|keep| whole(true, Some(keep)))
        }
        ["--version"] => {
            println!("Nark {}", env!("CARGO_PKG_VERSION"));
            Ok(ExitCode::SUCCESS)
        }
        ["--help"] => {
            println!("{USAGE}");
            Ok(ExitCode::SUCCESS)
        }
        ["--programs"] => never::programs().map(|said| {
            println!("{said}");
            ExitCode::SUCCESS
        }),
        [file, scale] => still(file, scale, false),
        [file, scale, "--shown"] => still(file, scale, true),
        [file, scale, "--out", out] => live(file, scale, Path::new(out), false),
        [file, scale, "--out", out, "--window"] => live(file, scale, Path::new(out), true),
        _ => Err(USAGE.into()),
    };
    done.unwrap_or_else(|why| {
        eprintln!("nark-linux: {why}");
        if args.first().is_none_or(|arg| arg == "--window" || arg == "--keep") {
            notice::show(&why, None);
        }
        ExitCode::from(2)
    })
}

/// From the screen to the clipboard, and to an agent if there is one.
fn whole(window: bool, keep: Option<Keep>) -> Result<ExitCode, String> {
    // What is missing is said before the person has written anything.
    let desk = Desk::look()?;
    desk.is_measured()?;
    clipboard::is_there()?;
    let post = Post::look()?;
    let Some((door, knocks)) = door::open()? else { return Ok(ExitCode::from(1)) };
    let taken_at = now();
    never::settle()?;
    let mut asked = Asked::now();
    let Some(file) = asked.answer(&knocks)? else {
        // From here on the key asks anew.
        drop((door, knocks));
        eprintln!("nark-linux: {NO_ANSWER}");
        notice::show(NO_ANSWER, None);
        asked.put_away()?;
        return Ok(ExitCode::from(2));
    };
    let seen = screen::take(&desk, &file)?;
    // One may have come up in between.
    never::may_be_taken()?;
    spans::since_key("caught");
    let ahead = desk.copies.then(Ahead::begin);
    let now = ahead.as_ref().map(Ahead::hand);
    let done = work(seen, taken_at, window || !desk.layers, &post, Some(knocks), now);
    let bare = ahead.and_then(Ahead::end);
    let (mut flow, end) = done?;
    drop(door);
    let kept = |png: &[u8]| keep.as_ref().map_or(Ok(()), |keep| keep.put(png));
    let End::Finished(made) = end else {
        bare.map_or(Ok(()), |png| kept(&png))?;
        return Ok(ExitCode::from(1));
    };
    let marked = finished(&flow, &made);
    spans::since("drawn", made.ended);
    let copied = clipboard::copy(&marked);
    spans::since("copied", made.ended);
    let kept = kept(&marked);
    let Some((to, text, data)) = made.letter else {
        copied?;
        kept?;
        post::nobody_told(&mut flow);
        return Ok(ExitCode::SUCCESS);
    };
    let is_copied = copied.is_ok();
    let wrong: Vec<String> = [copied, kept].into_iter().filter_map(Result::err).collect();
    let wrong = wrong.join("; and ");
    if !wrong.is_empty() {
        eprintln!("nark-linux: {wrong}");
    }
    let raw = marks::render(&made.picture, &[], made.crop).png();
    let letter = Ready { to, text, data, raw, marked, ended: made.ended };
    post.send(letter, &mut flow, is_copied, &wrong)?;
    Ok(if wrong.is_empty() { ExitCode::SUCCESS } else { ExitCode::from(2) })
}

fn still(file: &str, scale: &str, shown: bool) -> Result<ExitCode, String> {
    let picture = read(file, scale)?;
    // Without a desk GPUI would wait for ever, or panic.
    Desk::look()?;
    let flow = Rc::new(RefCell::new(by_hand(*picture.frame(), shown)));
    let sight = Sight::of(picture);
    show(over_all(), move |_, _, cx| cx.new(|cx| Stage::still(flow, sight, cx)))?;
    Ok(ExitCode::SUCCESS)
}

fn live(file: &str, scale: &str, out: &Path, window: bool) -> Result<ExitCode, String> {
    if out.extension().is_none_or(|kind| kind != "png") {
        return Err(USAGE.into());
    }
    // Said before the person has written anything.
    let folder = out.parent().filter(|folder| *folder != Path::new("")).unwrap_or(Path::new("."));
    if !folder.is_dir() {
        return Err(format!("there is no folder {}", folder.display()));
    }
    let (seen, desk) = (Seen::One(read(file, scale)?), Desk::look()?);
    let (flow, end) = work(seen, now(), window || !desk.layers, &Post::nobody(), None, None)?;
    let End::Finished(made) = end else { return Ok(ExitCode::from(1)) };
    let data: Value = flow::data(flow.take(), &made.marks, made.crop);
    write(out, &finished(&flow, &made))?;
    write(&out.with_extension("json"), format!("{data:#}\n").as_bytes())?;
    Ok(ExitCode::SUCCESS)
}

/// The clock of the person, as ISO 8601.
fn now() -> String {
    jiff::Zoned::now().strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

/// Lets the person work on what is seen: what they have made, and the flow as they have left it.
fn work(
    seen: Seen,
    taken_at: String,
    window: bool,
    post: &Post,
    knocks: Option<Knocks>,
    copies: Option<Sender<Bare>>,
) -> Result<(Flow, End), String> {
    let flow = Rc::new(RefCell::new(post.flow()));
    let (before, targets, its) = (Before::of(seen), post.targets.clone(), flow.clone());
    let options = if window { full_window() } else { over_all() };
    let end = show(options, move |ends, window, cx| {
        cx.new(|cx| {
            if let Some(knocks) = knocks {
                stage::goes_with(knocks, window, cx);
            }
            let mut stage = Stage::live(before, taken_at, its, &targets, ends, window, cx);
            stage.copies = copies;
            stage
        })
    })?;
    let nobody = Flow::new(false, None, Memory::default());
    Ok((flow.replace(nobody), end))
}

/// The one picture with the comments beside it, as PNG.
fn finished(flow: &Flow, made: &Made) -> Vec<u8> {
    let when = flow::when(&flow.take().taken_at);
    let origin = Origin { when: when.as_deref(), program: None };
    marks::render_png(&made.picture, &made.marks, made.crop, &origin, &System::default())
}

fn read(file: &str, scale: &str) -> Result<Picture, String> {
    let scale = scale.parse::<f32>().map_err(|_| USAGE)?;
    let image = image::open(file).map_err(|why| format!("{file}: {why}"))?.into_rgba8();
    let (width, height) = image.dimensions();
    Picture::new(width, height, scale, image.into_raw()).ok_or_else(|| USAGE.into())
}

fn write(file: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(file, bytes).map_err(|why| format!("{}: {why}", file.display()))
}

/// What a hand has done on this picture until now.
fn by_hand(frame: Frame, shown: bool) -> Flow {
    let mut flow = Flow::new(false, None, Memory::default());
    let taken_at = "2026-12-23T17:08:00+01:00".into();
    begin(
        &mut flow,
        Take { screen: 0, frame, only: None, bar: 0.0, program: Some("Browser".into()), taken_at },
    );
    for (place, text) in THREE {
        let end = point(place.x + place.width, place.y + place.height);
        flow.on(Input::Press { at: point(place.x, place.y), near: 8.0 });
        flow.on(Input::Release { at: end, free: false });
        flow.on(Input::Text(text.into()));
    }
    flow.on(Input::Enter { held: false, at: Instant::now() });
    let number = flow.view().tags.iter().find(|tag| tag.number == 2).map(|tag| tag.place);
    let at = number.map(|place| point(place.x + 6.0, place.y + 6.0));
    flow.on(Input::Hover(at));
    if let Some(at) = at.filter(|_| !shown) {
        flow.on(Input::Press { at, near: 8.0 });
        flow.on(Input::Release { at, free: false });
        flow.on(Input::Text(format!("{} Again.", THREE[1].1)));
    }
    flow
}

/// Puts the stage up and waits until it is gone.
fn show(
    options: WindowOptions,
    make: impl FnOnce(Ends, &mut Window, &mut App) -> Entity<Stage> + 'static,
) -> Result<End, String> {
    let (ends, end) = channel();
    let app = gpui_platform::application().with_quit_mode(QuitMode::Explicit);
    app.run(move |cx| open(options, ends, make, cx));
    end.try_recv().unwrap_or_else(|_| Err("the desk has closed it before the end".into()))
}

/// Over all of the output that has the focus, and with the keyboard.
fn over_all() -> WindowOptions {
    WindowOptions {
        titlebar: None,
        // Held at all four sides and without a size, it gets that of the output.
        window_bounds: Some(WindowBounds::Windowed(Bounds::default())),
        window_background: WindowBackgroundAppearance::Transparent,
        kind: WindowKind::LayerShell(LayerShellOptions {
            namespace: "nark".into(),
            layer: Layer::Overlay,
            anchor: Anchor::all(),
            // Bars make no room for it, and it lies over them.
            exclusive_zone: Some(px(-1.0)),
            keyboard_interactivity: KeyboardInteractivity::Exclusive,
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// An ordinary window that fills the screen. Another one can come before it and take the keyboard.
fn full_window() -> WindowOptions {
    // It asks for the whole screen; this is its size until the desk has answered.
    let screen = size(px(1280.0), px(800.0));
    WindowOptions {
        titlebar: Some(TitlebarOptions { title: Some("Nark".into()), ..Default::default() }),
        window_bounds: Some(WindowBounds::Fullscreen(Bounds::new(Default::default(), screen))),
        // Nothing shines through. But only then GPUI writes in grey, as on the layer, and not with
        // coloured edges, which are wrong on many a screen.
        window_background: WindowBackgroundAppearance::Transparent,
        app_id: Some("nark".into()),
        ..Default::default()
    }
}

fn open(
    options: WindowOptions,
    ends: Ends,
    make: impl FnOnce(Ends, &mut Window, &mut App) -> Entity<Stage> + 'static,
    cx: &mut App,
) {
    let fonts = brush::FONTS.map(Cow::Borrowed).to_vec();
    cx.text_system().add_fonts(fonts).expect("the fonts are part of the program");
    cx.on_window_closed(|cx, _| {
        cx.spawn(async |cx| {
            cx.background_executor().timer(ONE_MORE_TURN).await;
            cx.update(|cx| cx.quit());
        })
        .detach();
    })
    .detach();
    let failed = ends.clone();
    let opened = cx.open_window(options, move |window, cx| make(ends, window, cx));
    cx.spawn(async move |cx| {
        if let Err(why) = opened.await {
            let _ = failed.send(Err(format!("nothing can be shown here: {why}")));
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}
