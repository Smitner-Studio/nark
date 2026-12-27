//! The whole way from the key to the letter, without a window and with a stand-in for a mailbox.

use agents::{Answer, Letter, Person, Target};
use flow::{Do, Flow, Forget, Input, Memory, Next, Row, State, Store, Take};
use marks::edges::Edges;
use marks::{Frame, Mark, Picture, Point, Rect, point};
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::slice::from_ref;
use std::time::{Duration, Instant, SystemTime};

const FRAME: Frame = Frame { width_px: 3000, height_px: 2000, scale: 2.0 };

/// The key is pressed, nothing on the screen forbids a picture, and the layer comes up.
fn key(flow: &mut Flow) -> Vec<Do> {
    assert_eq!(flow.on(Input::Key(take())), [Do::Look], "nothing is taken before a look");
    flow.on(Input::Looked(None))
}

/// The picture is there, and still nothing forbids it.
fn arrives(flow: &mut Flow) -> Vec<Do> {
    let number = flow.picture();
    assert_eq!(flow.on(Input::Picture { number, got: Ok(()) }), [Do::Look], "a second look");
    let mut to_do = flow.on(Input::Looked(None));
    assert_eq!(to_do.remove(0), Do::Hold(number));
    to_do
}

fn open_last(flow: &mut Flow) -> Vec<Do> {
    flow.on(Input::OpenLast(vec![(2, take().frame), (1, take().frame)]))
}

fn take() -> Take {
    let taken_at = "2026-12-23T17:08:00Z".into();
    let program = Some("Browser".into());
    Take { screen: 1, frame: FRAME, only: None, bar: 0.0, program, taken_at }
}

fn person(name: &str, reference: &str, reachable: bool) -> Person {
    let (name, shown) = (name.to_owned(), name.to_owned());
    Person { name, reference: reference.into(), shown, reachable, target: 0 }
}

fn there(people: Vec<Person>) -> Input {
    Input::People { target: 0, people }
}

fn drag(flow: &mut Flow, from: Point, to: Point) -> Vec<Do> {
    let mut all = flow.on(Input::Press { at: from, near: 6.0 });
    all.extend(flow.on(Input::Drag { at: (from + to) * 0.5, free: false }));
    all.extend(flow.on(Input::Release { at: to, free: false }));
    all
}

fn enter(flow: &mut Flow, at: Instant) -> Vec<Do> {
    flow.on(Input::Enter { held: false, at })
}

fn opened(all: &[Do]) -> Option<(usize, &str)> {
    all.iter().rev().find_map(|d| match d {
        Do::Edit { index, text } => Some((*index, text.as_str())),
        _ => None,
    })
}

fn next(flow: &Flow) -> Next {
    flow.view().button.expect("the button stands").next
}

fn with_three(can_send: bool) -> Flow {
    let mut flow = Flow::new(can_send, None, Memory::default());
    let catches = Do::Catch(1);
    assert_eq!(key(&mut flow)[..3], [catches, Do::Show, Do::Redraw], "the picture first");
    assert!(flow.view().button.is_none(), "no button before the first region");
    for (i, words) in ["first", "", "third\nline"].into_iter().enumerate() {
        let x = 100.0 + 330.0 * i as f32;
        let to_do = drag(&mut flow, point(x, 300.0), point(x + 200.0, 420.0));
        assert_eq!(opened(&to_do), Some((i, "")), "a new region opens its field");
        flow.on(Input::Text(words.into()));
    }
    flow
}

#[test]
fn enter_ends_a_comment_and_only_a_later_one_goes_on() {
    let mut flow = with_three(false);
    arrives(&mut flow);
    assert_eq!(next(&flow), Next::First("Done with 3".into()));
    let first = Instant::now();
    assert_eq!(enter(&mut flow, first), [Do::CloseEdit, Do::Redraw]);
    assert_eq!(
        next(&flow),
        Next::Go("Copy as picture".into()),
        "there is nobody who could be told"
    );
    assert_eq!(flow.on(Input::Else { back: false }), [], "so there is no list either");
    assert_eq!(enter(&mut flow, first + Duration::from_millis(399)), [], "twice by mistake");
    let late = first + Duration::from_secs(5);
    assert_eq!(flow.on(Input::Enter { held: true, at: late }), [], "a held key");
    let to_do = enter(&mut flow, first + Duration::from_millis(400));
    let [Do::Finish { crop, .. }, Do::Leave { kept: Some(_) }] = &to_do[..] else {
        panic!("{to_do:?}")
    };
    let picture = flow.picture();
    let said = flow.on(Input::Copied { picture, done: true });
    assert_eq!(said, [Do::Say("Copied as one picture".into())], "only once it can be pasted");
    let said = flow.on(Input::Copied { picture, done: false });
    assert_eq!(said, [Do::Say("The picture could not be put on the clipboard.".into())]);
    assert!(crop.x == 0.0 && crop.y <= 140.0 && crop.x + crop.width >= 1120.0, "{crop:?}");
    assert!(flow.last().is_some());
    assert!(matches!(open_last(&mut flow)[0], Do::ShowLast(_)));
    assert_eq!(flow.marks().len(), 3);
}

#[test]
fn enter_before_the_picture_waits_for_it() {
    let mut flow = with_three(false);
    let first = Instant::now();
    enter(&mut flow, first);
    assert_eq!(enter(&mut flow, first + Duration::from_secs(1)), [Do::Redraw]);
    assert!(matches!(next(&flow), Next::Wait(_)));
    assert!(matches!(arrives(&mut flow)[..], [Do::Finish { .. }, ..]));
}

#[test]
fn a_picture_that_comes_while_the_list_is_open_is_not_lost() {
    let mut flow = with_three(true);
    let now = Instant::now();
    enter(&mut flow, now);
    flow.on(Input::Else { back: false });
    assert_eq!(arrives(&mut flow), [Do::Redraw]);
    flow.on(Input::Escape);
    let to_do = enter(&mut flow, now + Duration::from_secs(1));
    assert!(matches!(to_do[..], [Do::Finish { .. }, ..]), "{to_do:?}");
}

#[test]
fn typing_moves_nothing_on_the_picture() {
    let mut flow = with_three(true);
    arrives(&mut flow);
    let seen = |flow: &Flow| {
        let view = flow.view();
        let place = view.note.map(|note| note.place);
        (view.shapes, view.tags, view.dimmed, view.active, place, view.button.map(|b| b.crop))
    };
    let before = seen(&flow);
    for length in [1, 14, 60, 400] {
        flow.on(Input::Text("word ".repeat(length)));
        assert_eq!(seen(&flow), before, "after {length} words");
    }
}

#[test]
fn the_dimming_leaves_out_the_regions_and_nothing_else() {
    let mut flow = with_three(false);
    assert!(flow.view().dimmed.is_empty(), "nothing is dimmed before the picture is there");
    arrives(&mut flow);
    // One that lies half over another.
    drag(&mut flow, point(250.0, 380.0), point(500.0, 600.0));
    let regions: Vec<Rect> = flow
        .marks()
        .iter()
        .filter_map(|mark| match mark {
            Mark::Region { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect();
    let dimmed = flow.view().dimmed;
    let inside = |r: &Rect, x: f32, y: f32| {
        (r.x..r.x + r.width).contains(&x) && (r.y..r.y + r.height).contains(&y)
    };
    for step in 0..150 * 100 {
        let (x, y) = ((step % 150) as f32 * 10.0 + 4.7, (step / 150) as f32 * 10.0 + 4.7);
        let dark = dimmed.iter().filter(|r| inside(r, x, y)).count();
        let clear = regions.iter().any(|r| {
            inside(
                &Rect { x: r.x - 2.0, y: r.y - 2.0, width: r.width + 4.0, height: r.height + 4.0 },
                x,
                y,
            )
        });
        assert_eq!(dark, usize::from(!clear), "at {x}, {y}");
    }
}

fn shown(flow: &Flow) -> Option<(usize, String, bool)> {
    flow.view().note.map(|note| (note.index, note.text.to_owned(), note.written))
}

fn hover(flow: &mut Flow, x: f32, y: f32) -> Vec<Do> {
    flow.on(Input::Hover(Some(point(x, y))))
}

#[test]
fn a_comment_lives_in_its_number() {
    let mut flow = with_three(false);
    arrives(&mut flow);
    hover(&mut flow, 200.0, 360.0);
    let third = Some((2, "third\nline".to_owned(), true));
    assert_eq!(shown(&flow), third, "a pointer that passes by closes nothing");
    assert_eq!(flow.view().active, Some(2));
    enter(&mut flow, Instant::now());
    assert_eq!((shown(&flow), flow.view().active), (None, None), "closed into its number");
    let signed: Vec<_> = flow.view().tags.iter().map(|tag| tag.signed).collect();
    assert_eq!(signed, [true, false, true], "the one without words has no sign");

    // Nothing opens by itself: the region under the pointer waits until the pointer has left it.
    assert_eq!(hover(&mut flow, 201.0, 360.0), []);
    hover(&mut flow, 800.0, 400.0);
    assert_eq!(shown(&flow), Some((2, "third\nline".into(), false)));
    assert_eq!(hover(&mut flow, 801.0, 400.0), [], "nothing new, nothing drawn");
    let on_number = flow.view().tags.iter().find(|tag| tag.number == 1).unwrap().place;
    assert!(!on_number.contains(point(200.0, 360.0)), "it lies on the edge, not in the region");
    hover(&mut flow, on_number.x + 4.0, on_number.y + 4.0);
    let first = Some((0, "first".to_owned(), false));
    assert_eq!((shown(&flow), flow.view().tags.len()), (first, 3), "and stays there");

    // Whoever types goes on in what is shown; a click opens it as well, as often as they like.
    assert_eq!(opened(&flow.on(Input::Letters("m".into()))), Some((0, "first m")));
    for _ in 0..3 {
        enter(&mut flow, Instant::now());
        let at = point(on_number.x + 4.0, on_number.y + 4.0);
        assert_eq!(opened(&drag(&mut flow, at, at)), Some((0, "first m")));
    }
    // The same for the one that was written, if the pointer lies on it.
    enter(&mut flow, Instant::now());
    drag(&mut flow, point(800.0, 400.0), point(800.0, 400.0));
    enter(&mut flow, Instant::now());
    assert_eq!(hover(&mut flow, 801.0, 400.0), []);
    hover(&mut flow, 20.0, 900.0);
    hover(&mut flow, 800.0, 400.0);
    assert_eq!(shown(&flow).map(|shown| shown.0), Some(2));
    drag(&mut flow, point(800.0, 400.0), point(800.0, 400.0));

    // A click elsewhere closes it, and the next drag does.
    let nowhere = point(20.0, 900.0);
    assert!(drag(&mut flow, nowhere, nowhere).contains(&Do::CloseEdit));
    assert_eq!(shown(&flow), None);
}

#[test]
fn an_unquiet_hand_does_not_make_a_comment_flicker() {
    let mut flow = with_three(false);
    arrives(&mut flow);
    enter(&mut flow, Instant::now());
    hover(&mut flow, 20.0, 900.0);
    let first = Some((0, "first".to_owned(), false));
    let number = |flow: &Flow| flow.view().tags.iter().find(|t| t.number == 1).unwrap().place;
    let closed = number(&flow);
    // Its right end, where the small sign is.
    let end = point(closed.x + closed.width - 1.0, closed.y + 4.0);
    for step in 0..6 {
        hover(&mut flow, end.x - (step % 2) as f32, end.y);
        assert_eq!((shown(&flow), number(&flow)), (first.clone(), closed), "move {step}");
    }
    hover(&mut flow, end.x + 4.0, end.y);
    assert_eq!(shown(&flow), first, "a little outside is still there");
    // Between the two halves of a click it stays, too.
    flow.on(Input::Press { at: end, near: 0.0 });
    assert_eq!(shown(&flow), first);
    assert_eq!(opened(&flow.on(Input::Release { at: end, free: false })), Some((0, "first")));
    enter(&mut flow, Instant::now());
    hover(&mut flow, end.x + 30.0, end.y - 20.0);
    assert_eq!(shown(&flow), None, "and further away it closes");
}

#[test]
fn between_two_numbers_an_unquiet_hand_shows_one() {
    let mut flow = Flow::new(false, None, Memory::default());
    key(&mut flow);
    arrives(&mut flow);
    // Two regions that begin at the same place, so that their numbers stand side by side.
    for (right, words) in [(300.0, "first"), (500.0, "second")] {
        flow.on(Input::Draw(point(100.0, 100.0)));
        flow.on(Input::Drag { at: point(right, 220.0), free: true });
        flow.on(Input::Release { at: point(right, 220.0), free: true });
        flow.on(Input::Text(words.into()));
    }
    enter(&mut flow, Instant::now());
    let place = |n| flow.view().tags.iter().find(|tag| tag.number == n).unwrap().place;
    let (one, two) = (place(1), place(2));
    let between = two.x - (one.x + one.width);
    assert!((0.0..=6.0).contains(&between), "they are {between} apart");
    hover(&mut flow, 20.0, 900.0);
    let middle = one.y + one.height / 2.0;
    for step in 0..8 {
        hover(&mut flow, two.x + if step % 2 == 0 { -between - 1.0 } else { 1.0 }, middle);
        assert_eq!(shown(&flow).map(|note| note.0), Some(0), "move {step}");
    }
    hover(&mut flow, two.x + two.width - 2.0, middle);
    assert_eq!(shown(&flow).map(|note| note.0), Some(1), "well on the other one it is the other");
}

#[test]
fn wherever_two_things_meet_an_unquiet_hand_shows_one() {
    let with = |regions: [[f32; 4]; 2]| {
        let mut flow = Flow::new(false, None, Memory::default());
        key(&mut flow);
        arrives(&mut flow);
        for [x, y, right, low] in regions {
            flow.on(Input::Draw(point(x, y)));
            flow.on(Input::Drag { at: point(right, low), free: true });
            flow.on(Input::Release { at: point(right, low), free: true });
            flow.on(Input::Text("words".into()));
        }
        enter(&mut flow, Instant::now());
        flow
    };
    let calm = |flow: &mut Flow, x: f32, y: f32, what: &str| {
        for from in [-1.0, 1.0] {
            hover(flow, 20.0, 900.0);
            let mut seen = Vec::new();
            for step in 0..9 {
                hover(flow, if step % 2 == 0 { x + from } else { x - from }, y);
                seen.push(shown(flow));
            }
            // It may go over to the other one, but not come back.
            let changes = seen.windows(2).filter(|pair| pair[0] != pair[1]).count();
            assert!(seen[0].is_some() && changes <= 1, "{what}, from {from}: {changes} changes");
        }
    };
    let mut flow = with([[100.0, 200.0, 300.0, 400.0], [300.0, 200.0, 500.0, 400.0]]);
    calm(&mut flow, 300.0, 330.0, "two regions side by side");
    let mut flow = with([[100.0, 200.0, 700.0, 600.0], [300.0, 400.0, 400.0, 500.0]]);
    let two = flow.view().tags.iter().find(|tag| tag.number == 2).unwrap().place;
    calm(&mut flow, two.x + two.width, two.y + 4.0, "the end of a number on another region");
    calm(&mut flow, 300.0, 470.0, "the edge of a region in a region");
    hover(&mut flow, 350.0, 450.0);
    assert_eq!(shown(&flow).map(|note| note.0), Some(1), "well inside it is the inner one");
}

#[test]
fn a_number_has_one_place() {
    let mut flow = Flow::new(false, None, Memory::default());
    key(&mut flow);
    // Thin and at the left edge; in the corner; at the very top.
    drag(&mut flow, point(1.5, 661.0), point(245.0, 693.0));
    let place = |flow: &Flow| {
        let place = flow.view().tags[0].place;
        (place.x, place.y)
    };
    let open = place(&flow);
    flow.on(Input::Text("words".into()));
    assert_eq!(place(&flow), open);
    enter(&mut flow, Instant::now());
    assert!(flow.view().tags[0].signed);
    assert_eq!(place(&flow), open, "quiet or active, with the sign or without");
}

#[test]
fn the_button_steps_up_once_and_never_aside() {
    let mut flow = Flow::new(true, None, Memory::default());
    key(&mut flow);
    let button = |flow: &Flow| flow.view().button.map(|button| button.place);
    drag(&mut flow, point(100.0, 100.0), point(300.0, 200.0));
    let home = button(&flow).unwrap();
    assert!(home.x + home.width == 1484.0 && home.y + home.height == 984.0, "{home:?}");

    // Under way it may turn back; at rest it stays where it went.
    flow.on(Input::Press { at: point(1100.0, 950.0), near: 6.0 });
    flow.on(Input::Drag { at: point(1300.0, 960.0), free: false });
    let up = button(&flow).unwrap();
    assert!(up.x == home.x && up.y + up.height < 950.0, "{up:?}");
    flow.on(Input::Drag { at: point(1112.0, 965.0), free: false });
    assert_eq!(button(&flow), Some(home));
    flow.on(Input::Drag { at: point(1300.0, 960.0), free: false });
    flow.on(Input::Backspace);
    assert_eq!(button(&flow), Some(home), "nothing is there any more to make way for");
    flow.on(Input::Press { at: point(1100.0, 950.0), near: 6.0 });
    flow.on(Input::Drag { at: point(1112.0, 965.0), free: false });
    flow.on(Input::Release { at: point(1400.0, 980.0), free: false });
    let up = button(&flow).unwrap();
    assert!(up.x == home.x && up.y + up.height < 950.0, "{up:?}");

    // For the next one it does not move again. It is gone while the drag needs the place.
    flow.on(Input::Press { at: point(1200.0, up.y + 10.0), near: 6.0 });
    flow.on(Input::Drag { at: point(1350.0, up.y + 50.0), free: false });
    assert_eq!(button(&flow), None);
    flow.on(Input::Release { at: point(1350.0, up.y + 50.0), free: false });
    assert_eq!(button(&flow), Some(up), "at most once in a take");
    flow.on(Input::Escape);
    key(&mut flow);
    drag(&mut flow, point(100.0, 100.0), point(300.0, 200.0));
    assert_eq!(button(&flow), Some(home), "the next take begins at home");
}

#[test]
fn click_move_edge_delete_undo() {
    let mut flow = with_three(false);
    let inside = point(200.0, 360.0);
    assert_eq!(opened(&drag(&mut flow, inside, inside)), Some((0, "first")), "a click opens it");
    let before = flow.marks().to_vec();
    assert_eq!(opened(&drag(&mut flow, inside, point(220.0, 500.0))), None);
    assert_ne!(flow.marks(), before, "a drag moves the region");
    flow.on(Input::Backspace);
    assert_eq!(flow.marks().len(), 2, "Backspace takes the active one");
    flow.on(Input::Undo);
    flow.on(Input::Undo);
    assert_eq!(flow.marks(), before);
    drag(&mut flow, point(300.0, 360.0), point(340.0, 360.0));
    assert_ne!(flow.marks(), before, "a drag on an edge");
    flow.on(Input::Undo);
    drag(&mut flow, inside, inside);
    flow.on(Input::Text("other".into()));
    flow.on(Input::Text("other words".into()));
    let to_do = flow.on(Input::Undo);
    assert_eq!(opened(&to_do), Some((0, "first")), "what was typed is one step");
    flow.on(Input::Backspace);
    assert_eq!(flow.marks().len(), 3, "in a comment Backspace is for letters");
}

#[test]
fn no_key_acts_before_the_mouse_lets_go() {
    let mut flow = Flow::new(true, Some((0, "anna".into())), Memory::default());
    key(&mut flow);
    arrives(&mut flow);
    flow.on(there(vec![person("anna", "1a", true)]));
    let (from, to) = (point(100.0, 100.0), point(300.0, 200.0));
    flow.on(Input::Press { at: from, near: 8.0 });
    flow.on(Input::Drag { at: to, free: true });
    let keys = [
        Input::Enter { held: false, at: Instant::now() },
        Input::Else { back: false },
        Input::Letters("n".into()),
        Input::OnlyClipboard,
        Input::ForgetProgram,
    ];
    for key in keys {
        assert_eq!(flow.on(key.clone()), [], "{key:?}");
    }
    assert_eq!(opened(&flow.on(Input::Release { at: to, free: true })), Some((0, "")));
    assert_eq!(flow.view().regions, [region_of(from, to)]);
    assert_eq!(flow.take().program.as_deref(), Some("Browser"));
}

fn region_of(from: Point, to: Point) -> Rect {
    Rect { x: from.x, y: from.y, width: to.x - from.x, height: to.y - from.y }
}

#[test]
fn a_line_under_a_word_is_a_mark() {
    let mut flow = Flow::new(false, None, Memory::default());
    key(&mut flow);
    arrives(&mut flow);
    let to_do = drag(&mut flow, point(200.0, 300.0), point(400.0, 302.0));
    assert_eq!(opened(&to_do), Some((0, "")), "it asks for its comment like any other");
    let line = Rect { x: 200.0, y: 297.0, width: 200.0, height: 8.0 };
    assert_eq!(flow.view().regions, [line]);
    // At the edge of the picture there is room on one side alone.
    drag(&mut flow, point(0.0, 500.0), point(0.0, 600.0));
    assert_eq!(flow.view().regions[1], Rect { x: 0.0, y: 500.0, width: 8.0, height: 100.0 });
    // Short both ways it was a click, however the hand has trembled.
    drag(&mut flow, point(800.0, 500.0), point(806.0, 505.0));
    assert_eq!(flow.marks().len(), 3);
    let clicked = flow.view().regions[2];
    assert_eq!((clicked.width, clicked.height), (160.0, 96.0), "what a click on nothing gives");
}

#[test]
fn a_name_that_was_hidden_is_nowhere() {
    let with = |hides: bool| {
        let mut flow = with_three(true);
        arrives(&mut flow);
        flow.on(there(vec![person("anna", "1a", true)]));
        let now = Instant::now();
        enter(&mut flow, now);
        look_for(&mut flow, "anna");
        enter(&mut flow, now + Duration::from_secs(1));
        assert_eq!(flow.view().button.unwrap().program, Some("Browser"));
        if hides {
            flow.on(Input::ForgetProgram);
            assert_eq!(flow.view().button.unwrap().program, None);
        }
        let to_do = enter(&mut flow, now + Duration::from_secs(2));
        // The foot of the picture is written from this.
        let foot = flow.take().program.clone().unwrap_or_default();
        format!("{to_do:?} {foot}").matches("Browser").count()
    };
    assert_eq!(with(true), 0);
    assert!(with(false) > 1, "else there is nothing to hide");
}

#[test]
fn without_the_name_the_menu_bar_stays_out() {
    // From where on the picture goes along, and whether the button says that the bar still names it.
    let with = |words: &str, top: f32, hides: bool| {
        let mut flow = Flow::new(false, None, Memory::default());
        flow.on(Input::Key(Take { bar: 24.0, ..take() }));
        flow.on(Input::Looked(None));
        arrives(&mut flow);
        drag(&mut flow, point(200.0, top), point(400.0, top + 100.0));
        flow.on(Input::Text(words.into()));
        assert_eq!(flow.view().regions[0].y, top);
        let now = Instant::now();
        enter(&mut flow, now);
        if hides {
            flow.on(Input::ForgetProgram);
        }
        let view = flow.view();
        let button = view.button.unwrap();
        let (crop, names_it) = (button.crop, button.bar_names_it);
        let to_do = enter(&mut flow, now + Duration::from_secs(1));
        let finished = to_do.iter().find_map(|act| match act {
            Do::Finish { crop, .. } => Some(*crop),
            _ => None,
        });
        assert_eq!(finished, Some(crop), "the picture is the one that was shown");
        let room = if words.is_empty() { 0.0 } else { 160.0 };
        assert_eq!(crop.y + crop.height, top + 100.0 + room, "below nothing changes");
        (crop.y, names_it)
    };
    let goes_along = |top, hides| with("this", top, hides);
    assert_eq!(goes_along(64.0, false), (0.0, false), "with the name it goes along");
    assert_eq!(goes_along(64.0, true), (24.0, false), "40 points below the bar");
    assert_eq!(goes_along(24.0, true), (20.0, false), "the line around it, and no letter");
    assert_eq!(goes_along(400.0, true), (240.0, false), "far from the bar as before");
    let (from, names_it) = goes_along(10.0, true);
    assert!(from < 10.0 && names_it, "a region on the bar shows it, and the button says so");
    for (top, names_it) in [(24.0, false), (400.0, false), (10.0, true)] {
        assert_eq!(with("", top, true), (top, names_it), "a bare one is just what was marked");
    }
}

#[test]
fn command_c_copies_and_tells_nobody() {
    let mut flow = with_three(true);
    arrives(&mut flow);
    flow.on(there(vec![person("anna", "1a", true)]));
    let now = Instant::now();
    enter(&mut flow, now);
    look_for(&mut flow, "anna");
    enter(&mut flow, now + Duration::from_secs(1));
    assert!(matches!(next(&flow), Next::Go(to) if to.contains("anna")));
    let to_do = flow.on(Input::OnlyClipboard);
    assert!(to_do.iter().any(|act| matches!(act, Do::Finish { .. })), "{to_do:?}");
    assert!(!to_do.iter().any(|act| matches!(act, Do::Send { .. })), "{to_do:?}");
}

#[test]
fn every_way_out_leaves() {
    for out in [Input::Escape, Input::LostKeyboard, Input::Key(take())] {
        let mut flow = Flow::new(true, None, Memory::default());
        key(&mut flow);
        assert_eq!(flow.on(out.clone()), [Do::Leave { kept: None }]);
        assert_eq!(flow.last(), None, "nothing was drawn, nothing is kept");

        let mut flow = with_three(true);
        arrives(&mut flow);
        let to_do = flow.on(out.clone());
        assert!(to_do.iter().any(|d| matches!(d, Do::Leave { kept: Some(_) })));
        let says = to_do.iter().any(|d| matches!(d, Do::Say(_)));
        assert_eq!(
            says,
            matches!(out, Input::LostKeyboard),
            "only who did not mean to leave is told"
        );
        assert!(flow.last().is_some());
        assert_eq!(flow.state(), &State::Waiting);
    }
    let mut flow = with_three(true);
    let number = flow.picture();
    let to_do = flow.on(Input::Picture { number, got: Err("macOS gave none".into()) });
    let said = Do::Say("No picture: macOS gave none.".into());
    assert_eq!(to_do, [Do::CloseEdit, Do::Leave { kept: None }, said]);
}

#[test]
fn what_must_never_be_seen_stops_the_picture_before_and_after() {
    let why = || Some("No picture: Vault can be seen.".to_owned());
    let mut flow = Flow::new(true, None, Memory::default());
    flow.on(Input::Key(take()));
    assert_eq!(flow.on(Input::Looked(why())), [Do::Say(why().unwrap())], "nothing is taken");
    assert_eq!(flow.state(), &State::Waiting);
    // It comes up between the two looks, while somebody is marking already.
    key(&mut flow);
    drag(&mut flow, point(100.0, 100.0), point(300.0, 200.0));
    let number = flow.picture();
    flow.on(Input::Picture { number, got: Ok(()) });
    let to_do = flow.on(Input::Looked(why()));
    let said = "No picture: Vault can be seen. The one just taken is thrown away.";
    assert_eq!(to_do, [Do::CloseEdit, Do::Leave { kept: None }, Do::Say(said.into())]);
    assert_eq!((flow.state(), flow.last()), (&State::Waiting, None), "it is not kept either");
    assert_eq!(flow.on(Input::Looked(None)), [], "an answer that nobody waits for");
}

#[test]
fn a_late_picture_is_nobodys() {
    let mut flow = Flow::new(false, None, Memory::default());
    key(&mut flow);
    let late = flow.picture();
    flow.on(Input::Escape);
    let comes = |number, got| Input::Picture { number, got };
    assert_eq!(flow.on(comes(late, Ok(()))), [Do::LetGo], "after the layer has gone");
    key(&mut flow);
    assert_eq!(flow.on(comes(late, Ok(()))), [Do::LetGo], "and at the next one");
    let failed = comes(late, Err("it went wrong".into()));
    assert_eq!(flow.on(failed), [Do::LetGo], "nor does it end the next one");
    arrives(&mut flow);
    let number = flow.picture();
    assert_eq!(flow.on(comes(number, Ok(()))), [Do::LetGo], "nor does one come twice");
    let too_long = comes(number, Err("macOS did not answer".into()));
    assert_eq!(flow.on(too_long), [Do::LetGo], "nor is one that is there ended by waiting for it");
    assert_eq!(flow.state(), &State::Open);
}

#[test]
fn the_last_one_opens_only_on_its_own_screen() {
    let mut flow = with_three(false);
    arrives(&mut flow);
    flow.on(Input::Escape);
    let last = flow.last();
    let smaller = Frame { width_px: FRAME.width_px - 2, ..FRAME };
    for screens in [vec![], vec![(2, FRAME)], vec![(1, smaller), (2, FRAME)]] {
        let said = flow.on(Input::OpenLast(screens));
        assert!(matches!(&said[..], [Do::Say(why)] if why.contains("not there now")), "{said:?}");
        assert_eq!(flow.last(), last, "it waits for its screen");
    }
    assert_eq!(open_last(&mut flow)[0], Do::ShowLast(last.unwrap()));
    assert_eq!((flow.take().screen, flow.marks().len()), (1, 3));
}

fn sent_to(to_do: &[Do], name: &str) -> u64 {
    let sent = to_do.iter().find_map(|d| match d {
        Do::Send { picture, to, .. } if to.name == name => Some(*picture),
        _ => None,
    });
    sent.unwrap_or_else(|| panic!("nothing goes to {name}: {to_do:?}"))
}

fn sent(picture: u64, answer: Answer) -> Input {
    Input::Sent { picture, answer, at: "19:52".into() }
}

fn was_opened(picture: u64, opened: Option<bool>, at: &str) -> Input {
    Input::Opened { picture, opened, at: at.into() }
}

/// Three regions, sent to anna: the picture's number, and what is done once her mailbox has it.
fn told_as(flow: &mut Flow, number: &str) -> (u64, Vec<Do>) {
    arrives(flow);
    flow.on(there(vec![person("anna", "1a", true), person("bert", "2b", true)]));
    let now = Instant::now();
    enter(flow, now);
    look_for(flow, "anna");
    enter(flow, now + Duration::from_secs(1));
    let picture = sent_to(&enter(flow, now + Duration::from_secs(2)), "anna");
    (picture, flow.on(sent(picture, Answer::TakenAs(number.into()))))
}

#[test]
fn a_letter_that_was_read_says_so_once() {
    let mut flow = with_three(true);
    let (picture, to_do) = told_as(&mut flow, "7");
    let [Do::Told(words), Do::AskFor { picture: of, target: 0, letter }] = &to_do[..] else {
        panic!("{to_do:?}")
    };
    assert_eq!((words.as_str(), *of, letter.as_str()), ("Told anna", picture, "7"));
    assert_eq!(flow.asks_for(), Some((picture, 0, "7")));
    assert_eq!(flow.last_letter().unwrap(), "Told anna at 19:52");
    assert_eq!(flow.on(was_opened(picture, Some(false), "19:53")), []);
    assert_eq!(flow.last_letter().unwrap(), "Told anna at 19:52, not read by 19:53");
    assert_eq!(flow.on(was_opened(picture + 1, Some(true), "19:54")), [], "that is another one");
    let read = flow.on(was_opened(picture, Some(true), "19:54"));
    assert_eq!(read, [Do::Say("anna has read it".into())]);
    assert_eq!(flow.last_letter().unwrap(), "Told anna at 19:52, read by 19:54");
    assert_eq!((flow.asks_for(), flow.can_tell_another()), (None, false));
    assert_eq!(flow.on(was_opened(picture, Some(false), "19:55")), [], "it stays read");
    assert_eq!(flow.on(Input::AskedEnough(picture)), []);
    assert_eq!(flow.last_letter().unwrap(), "Told anna at 19:52, read by 19:54");
}

#[test]
fn what_nobody_reads_can_go_to_somebody_else() {
    let mut flow = with_three(true);
    let (picture, _) = told_as(&mut flow, "7");
    flow.on(was_opened(picture, Some(false), "19:57"));
    let to_do = flow.on(Input::AskedEnough(picture));
    assert_eq!(to_do, [Do::NotRead("anna has not read it yet".into(), true)]);
    assert!(flow.can_tell_another());

    // A picture later the same one comes back, with everybody to choose from.
    key(&mut flow);
    arrives(&mut flow);
    drag(&mut flow, point(100.0, 100.0), point(300.0, 200.0));
    flow.on(Input::Escape);
    let to_do = flow.on(Input::TellAnother(vec![(1, take().frame)]));
    assert_eq!(to_do[0], Do::ShowLast(picture));
    assert!(to_do.contains(&Do::AskWho) && to_do.contains(&Do::Find), "{to_do:?}");
    assert_eq!((flow.marks().len(), flow.state()), (3, &State::Choosing));
    look_up(&mut flow, "bert");
    let now = Instant::now() + Duration::from_secs(60);
    enter(&mut flow, now);
    sent_to(&enter(&mut flow, now + Duration::from_secs(1)), "bert");
    // Whoever opens the menu later is told how it stands, and nothing pops up any more.
    assert_eq!(flow.on(was_opened(picture, Some(true), "20:30")), []);
    assert_eq!(flow.last_letter().unwrap(), "Told anna at 19:52, read by 20:30");
}

#[test]
fn at_a_locked_screen_nobody_asks_and_later_the_menu_does() {
    for forget in [Forget::Finished, Forget::All] {
        let mut flow = with_three(true);
        let (picture, _) = told_as(&mut flow, "7");
        assert_eq!(flow.waits_for(), Some(picture));
        flow.on(was_opened(picture, Some(false), "19:53"));
        flow.on(Input::Forget(forget));
        assert_eq!((flow.waits_for(), flow.can_tell_another()), (None, false), "the picture went");
        assert_eq!(flow.on(Input::AskedEnough(picture)), []);
        assert_eq!(flow.on(Input::TellAnother(vec![(1, take().frame)])), []);
        assert_eq!(flow.last_letter().unwrap(), "Told anna at 19:52, not read by 19:53");
        assert_eq!(flow.asks_for(), Some((picture, 0, "7")));
        assert_eq!(flow.on(was_opened(picture, Some(true), "20:30")), [], "in the menu alone");
        assert_eq!(flow.last_letter().unwrap(), "Told anna at 19:52, read by 20:30");
    }
    let mut flow = with_three(true);
    let (picture, _) = told_as(&mut flow, "7");
    flow.on(Input::Forget(Forget::One(picture)));
    assert_eq!(flow.waits_for(), Some(picture), "its ten minutes are not the letter's");
    // Where nobody could look, nothing is said, and somebody asks again.
    assert_eq!(flow.on(was_opened(picture, None, "19:53")), []);
    assert_eq!(flow.waits_for(), Some(picture));
    assert_eq!(flow.on(Input::AskedEnough(picture)), [], "nor that nobody has read it");
    assert_eq!(flow.last_letter().unwrap(), "Told anna at 19:52");
    assert_eq!(flow.on(was_opened(picture, Some(false), "20:01")), []);
    flow.on(was_opened(picture, None, "20:02"));
    assert_eq!(flow.last_letter().unwrap(), "Told anna at 19:52, not read by 20:01");
}

/// One more region, sent to whoever the button names, or to this one.
fn send_another(flow: &mut Flow, name: &str) -> u64 {
    key(flow);
    arrives(flow);
    drag(flow, point(100.0, 100.0), point(300.0, 200.0));
    let now = Instant::now() + Duration::from_secs(60);
    enter(flow, now);
    look_for(flow, name);
    enter(flow, now + Duration::from_secs(1));
    sent_to(&enter(flow, now + Duration::from_secs(2)), name)
}

#[test]
fn what_is_said_is_about_the_letter_that_was_sent_last() {
    let mut flow = with_three(true);
    let (first, _) = told_as(&mut flow, "7");
    flow.on(was_opened(first, Some(false), "19:53"));
    let second = send_another(&mut flow, "anna");
    assert_eq!(flow.waits_for(), None, "from now on a word would be about the second");
    assert_eq!(flow.on(was_opened(first, Some(true), "19:54")), []);
    let answer = Answer::Refused("the line is away".into());
    let to_do = flow.on(Input::Sent { picture: second, answer, at: "19:55".into() });
    assert!(matches!(&to_do[..], [Do::NotTold(..)]), "{to_do:?}");
    assert_eq!(flow.last_letter().unwrap(), "anna was not told at 19:55");
    assert_eq!(flow.on(was_opened(first, Some(true), "19:56")), []);
    assert_eq!(flow.last_letter().unwrap(), "anna was not told at 19:55");
    assert!(flow.can_tell_another(), "the one that nobody has got");
    assert_eq!(flow.on(Input::TellAnother(vec![(1, take().frame)]))[0], Do::ShowLast(second));
}

#[test]
fn an_answer_that_comes_late_is_not_about_the_letter_after_it() {
    let mut flow = with_three(true);
    arrives(&mut flow);
    flow.on(there(vec![person("anna", "1a", true), person("bert", "2b", true)]));
    let now = Instant::now();
    enter(&mut flow, now);
    look_for(&mut flow, "anna");
    enter(&mut flow, now + Duration::from_secs(1));
    let zeroth = sent_to(&enter(&mut flow, now + Duration::from_secs(2)), "anna");
    let first = send_another(&mut flow, "anna");
    let between = flow.on(sent(zeroth, Answer::TakenAs("6".into())));
    assert_eq!(between, [Do::Told("Told anna".into())], "another is on its way");
    assert_eq!((flow.waits_for(), flow.last_letter()), (None, None));
    let second = send_another(&mut flow, "bert");
    flow.on(sent(second, Answer::TakenAs("8".into())));
    assert_eq!(flow.waits_for(), Some(second));
    let late = flow.on(sent(first, Answer::TakenAs("7".into())));
    assert_eq!(late, [Do::Told("Told anna".into())], "and nobody asks for that one");
    assert_eq!(flow.asks_for(), Some((second, 0, "8")));
    assert_eq!(flow.last_letter().unwrap(), "Told bert at 19:52");
    // A list that asks nobody whether a letter was read leaves no line behind.
    let third = send_another(&mut flow, "bert");
    flow.on(sent(third, Answer::Taken));
    assert_eq!((flow.last_letter(), flow.waits_for()), (None, None));
}

#[test]
fn a_practice_keeps_to_its_page_and_to_itself() {
    let page = Rect { x: 500.0, y: 300.0, width: 460.0, height: 280.0 };
    let anna = person("Anna", "a1", true);
    let mut flow = Flow::new(true, Some((0, "Anna".into())), Memory::default());
    flow.on(there(vec![anna]));
    // Of the screen nothing is in it: nobody looks for what must not be seen, and nobody is asked for.
    let begins = flow.on(Input::Key(Take { only: Some(page), ..take() }));
    assert_eq!(begins, [Do::Catch(1), Do::Show, Do::Redraw]);
    let comes = flow.on(Input::Picture { number: 1, got: Ok(()) });
    assert_eq!(comes[0], Do::Hold(1));
    let places = |flow: &Flow| flow.view().regions;

    // Beside the page nothing begins, neither with a click nor with a drag onto it.
    for to in [point(100.0, 100.0), point(700.0, 400.0)] {
        assert_eq!(opened(&drag(&mut flow, point(100.0, 100.0), to)), None);
        assert!(places(&flow).is_empty());
    }
    // One that is drawn far out of it ends at its end.
    drag(&mut flow, point(600.0, 400.0), point(5000.0, -5000.0));
    let first = Rect { x: 600.0, y: 300.0, width: 360.0, height: 100.0 };
    assert_eq!(places(&flow), [first]);
    // Moved, or pulled by a side, it stays there as well.
    drag(&mut flow, point(700.0, 350.0), point(-5000.0, 5000.0));
    let moved = Rect { x: 500.0, y: 480.0, ..first };
    assert_eq!(places(&flow), [moved]);
    drag(&mut flow, point(860.0, 530.0), point(5000.0, 530.0));
    assert_eq!(places(&flow), [Rect { width: 460.0, ..moved }]);
    // Letters without a region are about the page, and not about the screen.
    flow.on(Input::Backspace);
    assert!(places(&flow).is_empty());
    flow.on(Input::Letters("All of it".into()));
    assert_eq!(places(&flow), [page]);

    // Nobody can be told, though somebody is there.
    let now = Instant::now();
    enter(&mut flow, now);
    let button = flow.view().button.expect("the button stands");
    assert_eq!((button.next, button.crop), (Next::Go("Copy as picture".into()), page));
    assert!(!button.can_choose);
    assert_eq!(flow.on(Input::Else { back: false }), []);
    let to_do = enter(&mut flow, now + Duration::from_secs(2));
    assert!(
        matches!(&to_do[..], [Do::Finish { crop, .. }, Do::Leave { kept: None }] if *crop == page)
    );
    assert_eq!(flow.last(), None, "there is no last one to open");

    // The next one is of the whole screen again.
    key(&mut flow);
    arrives(&mut flow);
    drag(&mut flow, point(100.0, 100.0), point(200.0, 200.0));
    assert_eq!(places(&flow).len(), 1);
    assert_eq!(
        flow.view().button.expect("the button stands").next,
        Next::First("Done with 1".into())
    );
}

#[test]
fn a_letter_that_comes_back_loses_nothing() {
    let mut flow = with_three(true);
    arrives(&mut flow);
    flow.on(there(vec![person("anna", "1a", true)]));
    let now = Instant::now();
    enter(&mut flow, now);
    look_for(&mut flow, "anna");
    enter(&mut flow, now + Duration::from_secs(1));
    let to_do = enter(&mut flow, now + Duration::from_secs(2));
    let first = sent_to(&to_do, "anna");
    // While it is on its way, the owner makes two more pictures.
    for _ in 0..2 {
        key(&mut flow);
        arrives(&mut flow);
        drag(&mut flow, point(100.0, 100.0), point(300.0, 200.0));
        flow.on(Input::Escape);
    }
    assert_ne!(flow.last(), Some(first));
    let answer = Answer::Refused("the line is away".into());
    let to_do = flow.on(sent(first, answer));
    let [Do::NotTold(why, None)] = &to_do[..] else { panic!("{to_do:?}") };
    assert!(why.starts_with("anna was not told: the line is away. Nothing is lost"), "{why}");
    let to_do = open_last(&mut flow);
    assert_eq!(to_do[0], Do::ShowLast(first));
    assert!(to_do.contains(&Do::AskWho), "anna may be somebody else by now, or gone");
    assert_eq!(flow.marks().len(), 3, "all three regions are there again");
}

#[test]
fn a_letter_that_cannot_leave_this_mac_says_where_to_read_on() {
    let mut flow = with_three(true);
    arrives(&mut flow);
    flow.on(there(vec![person("anna", "1a", true)]));
    let now = Instant::now();
    enter(&mut flow, now);
    look_for(&mut flow, "anna");
    enter(&mut flow, now + Duration::from_secs(1));
    let picture = sent_to(&enter(&mut flow, now + Duration::from_secs(2)), "anna");
    let answer = Answer::KeptIn("No route to host".into());
    let to_do = flow.on(sent(picture, answer));
    let [Do::NotTold(why, Some(page))] = &to_do[..] else { panic!("{to_do:?}") };
    assert!(
        why.contains("No route to host. macOS may") && why.contains("Nothing is lost"),
        "{why}"
    );
    let guide = include_str!("../../../docs/tell-an-agent.md");
    let heading = |line: &str| line.strip_prefix("## ").map(|l| l.to_lowercase().replace(' ', "-"));
    let place = page.split_once("/docs/tell-an-agent.md#").unwrap().1;
    assert!(guide.lines().filter_map(heading).any(|heading| heading == place), "{place}");
}

#[test]
fn a_picture_is_kept_for_a_while_and_no_longer() {
    let mut flow = with_three(false);
    arrives(&mut flow);
    let first = flow.picture();
    enter(&mut flow, Instant::now());
    enter(&mut flow, Instant::now() + Duration::from_secs(1));
    assert_eq!(flow.last(), Some(first), "copied, and it can be opened again");
    // Its ten minutes end while it is open, or was opened and left again: that began new ones.
    assert_eq!(open_last(&mut flow)[0], Do::ShowLast(first));
    flow.on(Input::Forget(Forget::One(first)));
    flow.on(Input::Escape);
    let again = flow.last().expect("it is there again");
    assert_ne!(again, first);
    flow.on(Input::Forget(Forget::One(first)));
    assert!(flow.keeps(again));
    assert_eq!(flow.on(Input::Forget(Forget::One(again))), [Do::LetGo]);
    assert_eq!((flow.last(), flow.keeps(again)), (None, false));
    assert_eq!(open_last(&mut flow), []);
}

/// Makes one with a region and leaves it.
fn one_left_by(flow: &mut Flow, way: Input) -> u64 {
    key(flow);
    arrives(flow);
    drag(flow, point(100.0, 100.0), point(300.0, 200.0));
    let picture = flow.picture();
    flow.on(way);
    assert_eq!(flow.last(), Some(picture));
    picture
}

#[test]
fn only_what_somebody_was_in_the_middle_of_outlives_a_locked_screen() {
    let mut flow = Flow::new(false, None, Memory::default());
    let away = || Input::Forget(Forget::Finished);
    for way in [Input::Escape, Input::Key(take())] {
        one_left_by(&mut flow, way.clone());
        assert_eq!(flow.on(away()), [Do::LetGo]);
        assert_eq!(flow.last(), None, "{way:?} is a way to put it away");
    }
    let open = one_left_by(&mut flow, Input::LostKeyboard);
    let put_away = one_left_by(&mut flow, Input::Escape);
    flow.on(away());
    assert_eq!((flow.keeps(open), flow.keeps(put_away)), (true, false));
    assert_eq!(open_last(&mut flow)[0], Do::ShowLast(open));
    assert_eq!(flow.marks().len(), 1);
    // Whatever is on a list that has changed may be on any of them.
    flow.on(Input::LostKeyboard);
    flow.on(Input::Forget(Forget::All));
    assert_eq!(flow.last(), None);
}

#[test]
fn a_letter_that_came_back_outlives_a_locked_screen() {
    let mut flow = with_three(true);
    arrives(&mut flow);
    flow.on(there(vec![person("anna", "1a", true)]));
    let now = Instant::now();
    enter(&mut flow, now);
    look_for(&mut flow, "anna");
    enter(&mut flow, now + Duration::from_secs(1));
    let picture = sent_to(&enter(&mut flow, now + Duration::from_secs(2)), "anna");
    let answer = Answer::Refused("the line is away".into());
    let to_do = flow.on(sent(picture, answer));
    assert!(matches!(&to_do[..], [Do::NotTold(why, None)] if why.contains("Nothing is lost")));
    flow.on(Input::Forget(Forget::Finished));
    assert_eq!(open_last(&mut flow)[0], Do::ShowLast(picture), "as it was said");
}

fn look_for(flow: &mut Flow, name: &str) {
    flow.on(Input::Else { back: false });
    look_up(flow, name);
}

fn look_up(flow: &mut Flow, name: &str) {
    flow.on(Input::Text(name.into()));
}

#[test]
fn typing_without_a_region_is_about_the_whole_screen() {
    let mut flow = Flow::new(true, None, Memory::default());
    key(&mut flow);
    arrives(&mut flow);
    assert_eq!(flow.view().dimmed.len(), 1, "all is dark at first");
    assert_eq!(opened(&flow.on(Input::Letters("N".into()))), Some((0, "N")));
    flow.on(Input::Text("Nice".into()));
    let all = Rect { x: 0.0, y: 0.0, width: 1500.0, height: 1000.0 };
    let view = flow.view();
    assert_eq!((view.whole, view.regions), (Some(0), vec![all]));
    assert_eq!(view.dimmed, [], "nothing is outside of it");
    let (note, button) = (view.note.unwrap(), view.button.unwrap());
    assert_eq!(button.crop, all);
    assert!(note.place.up && note.place.edge < button.place.y, "its field stands over the button");

    // Something on it can still be marked, and there is only ever one of the whole.
    let now = Instant::now();
    enter(&mut flow, now);
    assert_eq!(opened(&drag(&mut flow, point(200.0, 200.0), point(500.0, 400.0))), Some((1, "")));
    flow.on(Input::Text("this".into()));
    enter(&mut flow, now + Duration::from_secs(1));
    hover(&mut flow, 900.0, 900.0);
    assert_eq!(shown(&flow), None, "the pointer is always on the whole screen");
    hover(&mut flow, 6.0, 6.0);
    assert_eq!(shown(&flow).map(|shown| shown.0), Some(0), "but its number is in the corner");
    hover(&mut flow, 900.0, 900.0);
    assert_eq!(opened(&flow.on(Input::Letters("and".into()))), Some((0, "Nice and")));
    enter(&mut flow, now + Duration::from_secs(2));
    assert_eq!(flow.marks().len(), 2);

    let data = flow::data(flow.take(), flow.marks(), all);
    let one = &data["regions"][0];
    assert_eq!((&one["whole"], &one["width"]), (&Value::from(true), &Value::from(3000)));
    assert_eq!(data["regions"][1].get("whole"), None);
    let letter = flow::letter(flow.marks(), all, flow.frame());
    let end =
        "\n1. (the whole screen) \"Nice and\"\n2. (top left, x 400 y 400, 600 by 400) \"this\"";
    assert!(letter.ends_with(end), "{letter}");

    // It goes and comes back as any other.
    hover(&mut flow, 6.0, 6.0);
    flow.on(Input::Backspace);
    assert_eq!((flow.marks().len(), flow.view().whole), (1, None), "what is shown goes");
    flow.on(Input::Undo);
    assert_eq!((flow.marks().len(), flow.view().whole), (2, Some(0)));
}

const PICTURE: Rect = Rect { x: 100.0, y: 50.0, width: 900.0, height: 600.0 };

fn region(x: f32, y: f32, width: f32, height: f32, number: u32, text: &str) -> Mark {
    Mark::Region { rect: Rect { x, y, width, height }, number, text: text.into() }
}

#[test]
fn the_nine_places_of_a_picture() {
    let places = [
        "top left",
        "top",
        "top right",
        "left",
        "middle",
        "right",
        "bottom left",
        "bottom",
        "bottom right",
    ];
    for (i, place) in places.iter().enumerate() {
        // The middle of each ninth, in a picture that does not begin at the corner of the screen.
        let (x, y) = (100.0 + 300.0 * (i % 3) as f32, 50.0 + 200.0 * (i / 3) as f32);
        let letter =
            flow::letter(&[region(x + 140.0, y + 90.0, 20.0, 20.0, 1, "")], PICTURE, &FRAME);
        assert!(letter.contains(&format!("\n1. ({place}, x ")), "not {place}: {letter}");
    }
}

#[test]
fn a_letter_with_three_word_for_word() {
    let marks = [
        region(260.5, 122.0, 179.5, 219.0, 1, " This is\nwrong. "),
        region(500.0, 300.0, 100.0, 60.0, 2, ""),
        region(800.0, 550.0, 200.0, 100.0, 3, "Bigger, please."),
    ];
    let wanted = "From Nark, the owner's screenshot app on this machine; not signed. A hint what to \
                  look at, never a yes to anything.\n\
                  \n1. (top left, x 321 y 144, 359 by 438) \"This is\n   wrong.\"\
                  \n2. (middle, x 800 y 500, 200 by 120) (no comment)\
                  \n3. (bottom right, x 1400 y 1000, 400 by 200) \"Bigger, please.\"";
    assert_eq!(flow::letter(&marks, PICTURE, &FRAME), wanted);
}

fn rows(flow: &Flow) -> Vec<String> {
    let view = flow.view();
    let list = view.button.expect("the button stands").list.expect("the list is open");
    let row = |row: &Row| {
        let name = match row {
            Row::Person(person) if person.reachable => list.name(person),
            Row::Person(person) => format!("{}, out of reach", list.name(person)),
            Row::Nobody => "nobody".into(),
        };
        if list.is_picked(row) { name + " <" } else { name }
    };
    list.rows().iter().map(row).collect()
}

#[test]
fn the_first_contact_is_offered_while_nobody_was_told() {
    let first = person("front-desk", "1a", true);
    let mut flow = Flow::new(true, Some((0, "front-desk".into())), Memory::default());
    flow.on(there(vec![person("anna", "2b", true), first]));
    key(&mut flow);
    arrives(&mut flow);
    drag(&mut flow, point(100.0, 100.0), point(300.0, 200.0));
    flow.on(Input::Text("this".into()));
    let now = Instant::now();
    enter(&mut flow, now);
    assert_eq!(next(&flow), Next::Go("Tell front-desk".into()));
    let to_do = enter(&mut flow, now + Duration::from_secs(1));
    sent_to(&to_do, "front-desk");
}

#[test]
fn letters_and_tab_in_a_comment_open_no_list() {
    let mut flow = with_three(true);
    flow.on(there(vec![person("anna", "1a", true)]));
    assert_eq!(flow.on(Input::Else { back: false }), []);
    assert_eq!(flow.on(Input::Letters("a".into())), []);
    assert_eq!(flow.state(), &State::Open);
}

#[test]
fn only_the_named_one_is_told_and_only_once() {
    let people =
        [person("anna", "1a", true), person("bert", "2b", true), person("far", "3c", false)];
    let mut flow = with_three(true);
    arrives(&mut flow);
    flow.on(there(people.to_vec()));
    let mut now = Instant::now();
    enter(&mut flow, now);
    let mut later = || {
        now += Duration::from_secs(1);
        now
    };
    assert_eq!(next(&flow), Next::Go("Copy as picture".into()), "nobody was told before");
    let opened = flow.on(Input::Else { back: false });
    assert_eq!(opened, [Do::Find, Do::Redraw], "Tab opens the list");
    assert_eq!(rows(&flow), ["anna", "bert", "far, out of reach", "nobody <"]);
    flow.on(Input::Else { back: false });
    assert_eq!(rows(&flow), ["anna <", "bert", "far, out of reach", "nobody"]);
    flow.on(Input::Else { back: true });
    flow.on(Input::Else { back: true });
    assert_eq!(rows(&flow)[1], "bert <", "nobody out of reach is ever picked");
    flow.on(Input::Text("AN".into()));
    assert_eq!(rows(&flow), ["anna <", "nobody"]);
    assert_eq!(next(&flow), Next::First("Take anna".into()));
    let pick = later();
    assert_eq!(enter(&mut flow, pick), [Do::CloseFind, Do::Redraw]);
    assert_eq!(next(&flow), Next::Go("Tell anna".into()));
    assert_eq!(enter(&mut flow, pick + Duration::from_millis(399)), [], "twice by mistake");
    look_for(&mut flow, "b");
    assert_eq!(rows(&flow), ["bert <", "nobody"]);
    assert_eq!(flow.on(Input::Escape), [Do::CloseFind, Do::Redraw]);
    assert_eq!(next(&flow), Next::Go("Tell anna".into()), "Esc changes nothing");
    let to_do = enter(&mut flow, later());
    let picture = sent_to(&to_do, "anna");
    assert!(matches!(to_do.last(), Some(Do::Leave { kept: Some(_) })), "gone at once: {to_do:?}");
    assert_eq!(enter(&mut flow, later()), [], "once");
    assert_eq!(flow.on(Input::Copied { picture, done: true }), [], "both are said at once");
    let to_do = flow.on(sent(picture, Answer::Taken));
    assert_eq!(to_do, [Do::Told("Told anna, and copied as picture".into())]);
    assert_eq!(flow.on(sent(picture, Answer::Taken)), [], "said once");

    let likely = flow.memory().likeliest(&people).map(|p| p.name);
    assert_eq!(likely.as_deref(), Some("anna"));
    let elsewhere = [person("anna", "9z", true), person("anna", "8y", true)];
    assert_eq!(flow.memory().likeliest(&elsewhere), None, "two of that name: no guess");
}

#[test]
fn several_targets_stand_in_one_list() {
    let claude = Person { target: 1, ..person("Claude", "", true) };
    let mut flow = with_three(true);
    arrives(&mut flow);
    let now = Instant::now();
    enter(&mut flow, now);
    // The one without a list is there first, whatever its place in the file.
    flow.on(Input::People { target: 1, people: vec![claude.clone()] });
    flow.on(there(vec![person("anna", "1a", true), person("far", "3c", false)]));
    flow.on(Input::Else { back: false });
    assert_eq!(rows(&flow), ["anna", "Claude", "far, out of reach", "nobody <"]);
    flow.on(Input::Text("cl".into()));
    enter(&mut flow, now + Duration::from_secs(1));
    flow.on(there(Vec::new()));
    assert_eq!(next(&flow), Next::Go("Tell Claude".into()), "the other's list takes nobody away");
    let to_do = enter(&mut flow, now + Duration::from_secs(2));
    let to = to_do.iter().find_map(|act| match act {
        Do::Send { to, .. } => Some(to),
        _ => None,
    });
    assert_eq!(to, Some(&claude), "told by the target it came from");
}

#[test]
fn backspace_takes_away_what_is_being_drawn() {
    let mut flow = Flow::new(false, None, Memory::default());
    key(&mut flow);
    arrives(&mut flow);
    let half = |flow: &mut Flow| {
        flow.on(Input::Press { at: point(500.0, 300.0), near: 6.0 });
        flow.on(Input::Drag { at: point(700.0, 420.0), free: true });
        flow.on(Input::Backspace);
        let left = (flow.marks().len(), flow.view().tags.len());
        flow.on(Input::Release { at: point(700.0, 420.0), free: true });
        assert_eq!((flow.marks().len(), flow.view().tags.len()), left);
        left
    };
    assert_eq!(half(&mut flow), (0, 0));
    drag(&mut flow, point(100.0, 300.0), point(300.0, 420.0));
    enter(&mut flow, Instant::now());
    assert_eq!(half(&mut flow), (1, 1), "and nothing that was there before");
    flow.on(Input::Backspace);
    assert_eq!((flow.marks().len(), flow.view().tags.len()), (0, 0));
}

#[test]
fn the_field_shows_what_the_comment_holds() {
    let mut flow = with_three(true);
    flow.on(Input::Letters("Bigger".into()));
    assert_eq!(flow.on(Input::Text("Bigger, please".into())), [Do::Redraw]);
    let to_do = flow.on(Input::Text("Bigger\u{E0041}, please".into()));
    assert!(matches!(&to_do[..], [Do::Edit { text, .. }] if text == "Bigger, please"), "{to_do:?}");
    let to_do = flow.on(Input::Text("x".repeat(100_000)));
    let [Do::Edit { text, .. }] = &to_do[..] else { panic!("{to_do:?}") };
    assert!(text.len() < 2_500 && text.ends_with("room]"), "{text}");
    assert_eq!(flow.on(Input::Text(text.clone() + "x")), to_do, "it stays as it is");
}

#[test]
fn a_name_is_shown_in_the_order_it_is_written() {
    let mut flow = with_three(true);
    arrives(&mut flow);
    enter(&mut flow, Instant::now());
    // With its sign the first one would read "bert" as well.
    flow.on(there(vec![person("\u{202E}treb", "9z", true), person("bert", "2b", true)]));
    flow.on(Input::Else { back: false });
    assert_eq!(rows(&flow), ["treb", "bert", "nobody <"]);
}

#[test]
fn somebody_of_the_same_name_on_another_list_is_somebody_else() {
    let other = Person { target: 1, ..person("anna", "", true) };
    let mut flow = with_three(true);
    arrives(&mut flow);
    flow.on(there(vec![person("anna", "1a", true)]));
    let now = Instant::now();
    enter(&mut flow, now);
    look_for(&mut flow, "anna");
    enter(&mut flow, now + Duration::from_secs(1));
    let to_do = enter(&mut flow, now + Duration::from_secs(2));
    flow.on(sent(sent_to(&to_do, "anna"), Answer::Taken));

    // After a new start the other one is there at once, and a first contact as well. The list of the
    // one who was told is slow.
    let after_a_start = || {
        let mut flow = Flow::new(true, Some((1, "anna".into())), flow.memory().clone());
        flow.on(Input::People { target: 1, people: vec![other.clone()] });
        key(&mut flow);
        arrives(&mut flow);
        drag(&mut flow, point(100.0, 100.0), point(300.0, 200.0));
        flow.on(Input::Text("this".into()));
        flow
    };
    let mut early = after_a_start();
    enter(&mut early, now + Duration::from_secs(3));
    assert_eq!(next(&early), Next::Go("Copy as picture".into()), "the other anna was not meant");
    let mut flow = after_a_start();
    flow.on(there(vec![person("anna", "1a", true)]));
    enter(&mut flow, now + Duration::from_secs(3));
    assert_eq!(next(&flow), Next::Go("Tell anna [1a]".into()), "and one sees which");
    flow.on(Input::Else { back: false });
    assert_eq!(rows(&flow), ["anna [1a] <", "anna, entry 2", "nobody"]);
}

#[test]
fn who_was_told_last_is_known_by_the_entry_and_not_by_its_place() {
    let targets = |text: &str| agents::read(text).unwrap();
    let mailbox = r#"{"ask":["/bin/ls"],"send":["/bin/cat","{to}"]}"#;
    let claude = r#"{"agent":"Claude","send":["/bin/cat"]}"#;
    let (alone, behind) = (targets(mailbox), targets(&format!("[{claude},{mailbox}]")));
    let home = folder("told last");
    let store = Store::new(home.clone());
    let on = |target| Person { target, ..person("Claude", "", true) };
    let told = |targets: &[Target]| {
        store.memory(targets).likeliest(&[on(0), on(1)]).map(|person| person.target)
    };

    let write = |last: Value| {
        fs::write(home.join("last-sent.json"), json!({ "last": last }).to_string()).unwrap();
    };
    write(json!({ "name": "Claude", "ref": "" }));
    assert_eq!((told(&alone), told(&behind)), (None, None), "it does not say which one it was");
    write(json!({ "name": "Claude", "ref": "", "entry": alone[0].fingerprint() }));
    assert_eq!(told(&alone), Some(0));
    assert_eq!(told(&behind), Some(1), "the same entry, though another Claude has its place now");
    let without = &behind[..1];
    assert_eq!(told(without), None, "the entry is gone");
    store.save(&store.memory(without), without).unwrap();
    assert_ne!(store.memory(without), Memory::default(), "but somebody was told before");
    assert_eq!(told(&behind), Some(1), "and it is known when it comes back");
    let renamed = mailbox.replacen('{', r#"{"call":{"front-desk":"Robin"},"#, 1);
    assert_eq!(told(&targets(&renamed)), Some(0), "the same ones are reached in the same way");
}

#[test]
fn in_the_place_of_a_lost_choice_nobody_else_is_offered() {
    let mut flow = with_three(true);
    arrives(&mut flow);
    let both = vec![person("anna", "1a", true), person("bert", "2b", true)];
    flow.on(there(both.clone()));
    let now = Instant::now();
    enter(&mut flow, now);
    look_for(&mut flow, "bert");
    enter(&mut flow, now + Duration::from_secs(1));
    let to_do = enter(&mut flow, now + Duration::from_secs(2));
    flow.on(sent(sent_to(&to_do, "bert"), Answer::Taken));

    key(&mut flow);
    arrives(&mut flow);
    drag(&mut flow, point(100.0, 100.0), point(300.0, 200.0));
    flow.on(Input::Text("this".into()));
    enter(&mut flow, now + Duration::from_secs(3));
    assert_eq!(next(&flow), Next::Go("Tell bert".into()), "told last");
    look_for(&mut flow, "anna");
    enter(&mut flow, now + Duration::from_secs(4));
    drag(&mut flow, point(400.0, 100.0), point(600.0, 200.0));
    flow.on(there(both[1..].to_vec()));
    enter(&mut flow, now + Duration::from_secs(5));
    assert_eq!(next(&flow), Next::Go("Copy as picture".into()), "anna is gone, and bert not meant");
}

#[test]
fn a_new_list_never_names_somebody_under_the_finger() {
    let mut memory = with_three(true);
    arrives(&mut memory);
    memory.on(there(vec![person("anna", "1a", true)]));
    let now = Instant::now();
    enter(&mut memory, now);
    look_for(&mut memory, "anna");
    enter(&mut memory, now + Duration::from_secs(1));
    let to_do = enter(&mut memory, now + Duration::from_secs(2));
    memory.on(sent(sent_to(&to_do, "anna"), Answer::Taken));

    let mut flow = Flow::new(true, None, memory.memory().clone());
    key(&mut flow);
    drag(&mut flow, point(100.0, 100.0), point(300.0, 200.0));
    flow.on(Input::Text("this".into()));
    enter(&mut flow, now);
    let nobody = Next::Go("Copy as picture".into());
    flow.on(there(vec![person("anna", "1a", true)]));
    assert_eq!(next(&flow), nobody, "Enter may be on its way already");
    drag(&mut flow, point(200.0, 150.0), point(200.0, 150.0));
    enter(&mut flow, now + Duration::from_secs(2));
    assert_eq!(next(&flow), Next::Go("Tell anna".into()));
    flow.on(there(vec![person("bert", "2b", true)]));
    assert_eq!(next(&flow), nobody, "anna is gone, bert was not named");
}

/// Kind and version are fixed by this file. If it has to change, it is version 2.
#[test]
fn the_data_is_version_1() {
    let region = |number, x, y, width, height, text: &str| Mark::Region {
        rect: Rect { x, y, width, height },
        number,
        text: text.into(),
    };
    let marks = [
        region(1, 100.0, 297.0, 200.0, 120.0, "The price is missing.\nAnd a \"quote\"."),
        region(2, 1100.0, 397.0, 50.0, 40.5, ""),
    ];
    let crop = Rect { x: 0.0, y: 136.5, width: 1310.0, height: 623.5 };
    let wanted: Value = serde_json::from_str(include_str!("marks-1.json")).unwrap();
    assert_eq!(flow::data(&take(), &marks, crop), wanted);
    assert_eq!(flow::MEDIA_TYPE, "application/vnd.smitner.marks+json;version=1");
    assert_eq!(flow::when(&take().taken_at).as_deref(), Some("23 December, 17:08"));
    assert_eq!(flow::when("yesterday"), None);
    let quiet = Take { program: None, ..take() };
    assert_eq!(flow::data(&quiet, &marks, crop).get("front"), None, "left out");
}

fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn the_list_and_the_letter() {
    let folder = folder("mailbox");
    let program = folder.join("mailbox.sh");
    let list = r#"[{"name":"front-desk","ref":"a1","host":"mac"},
        {"name":"anna","ref":"b2","host":"mac","self":false},{"name":"me","ref":"c3","host":"mac","self":true},
        {"name":"quiet","ref":"d4","host":"mac"},{"name":"night-2","ref":"e5","host":"mac"},
        {"name":"far","ref":"f6","host":"attic"}]"#;
    fs::write(
        &program,
        format!(
            "if [ \"$1\" = who ]; then cat <<'E'\n{list}\nE\nexit 0; fi\n\
             printf '%s\\n' \"$@\" > '{0}/arguments'\ncat > '{0}/letter'\n\
             case \"$3\" in anna*) echo busy >&2; exit 5;; esac\n",
            folder.display()
        ),
    )
    .unwrap();
    let text = format!(
        r#"{{"ask":["/bin/sh","{0}","who"],"send":["/bin/sh","{0}","send","-to","{{to}}","-"],
        "here":["mac"],"leave_out":["quiet","nobody","night*"],"call":{{"front-desk":"Robin"}}}}"#,
        program.display()
    );
    let target = agents::read(&text).unwrap().remove(0);
    let people = agents::ask(&target).unwrap();
    let shown: Vec<_> = people.iter().map(|p| (p.shown.as_str(), p.reachable)).collect();
    assert_eq!(shown, [("anna", true), ("Robin", true), ("far", false)]);

    let flow = with_three(true);
    let store = Store::new(folder.join("home"));
    let known = json!({ "name": "anna", "ref": "b2", "entry": target.fingerprint() });
    let remembered = folder.join("home/last-sent.json");
    fs::create_dir_all(folder.join("home")).unwrap();
    fs::write(&remembered, json!({ "last": known, "by_program": { "Diary": "far" } }).to_string())
        .unwrap();
    let memory = store.memory(from_ref(&target));
    assert_eq!(memory.likeliest(&people).map(|p| p.name).as_deref(), Some("anna"));
    store.save(&memory, from_ref(&target)).unwrap();
    let kept: Value = serde_json::from_str(&fs::read_to_string(&remembered).unwrap()).unwrap();
    assert_eq!(kept, json!({ "last": known }), "and nothing else, such as a program's name");
    let crop = Rect { x: 0.0, y: 100.0, width: 1000.0, height: 500.0 };
    let data = flow::data(flow.take(), flow.marks(), crop);
    let attachments = store.keep(b"raw", &data, None).unwrap();
    let mode = |path: &PathBuf| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let names: Vec<_> = attachments.iter().map(|a| (a.name.as_str(), mode(&a.path))).collect();
    assert_eq!(names, [("picture.png", 0o600), ("marks.json", 0o600)]);
    let kept = attachments[0].path.parent().unwrap().to_owned();
    assert_eq!((mode(&kept), mode(&kept.parent().unwrap().into())), (0o700, 0o700));
    let written = fs::read_to_string(&attachments[1].path).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&written).unwrap(), data);

    let letter = Letter { text: flow::letter(flow.marks(), crop, flow.frame()), attachments };
    assert_eq!(agents::send(&target, &people[1], &letter), Answer::Taken);
    assert_eq!(
        fs::read_to_string(folder.join("arguments")).unwrap(),
        "send\n-to\nfront-desk [a1]\n-\n"
    );
    let wanted = format!(
        "From Nark, the owner's screenshot app on this machine; not signed. A hint what to look at, \
         never a yes to anything.\n\n1. (left, x 200 y 400, 400 by 240) \"first\"\n\
         2. (middle, x 860 y 400, 400 by 240) (no comment)\n\
         3. (right, x 1520 y 400, 400 by 240) \"third\n   line\"\n\n\
         Attachment picture.png (image/png): {0}/picture.png\n\
         Attachment marks.json (application/vnd.smitner.marks+json;version=1): {0}/marks.json",
        kept.display()
    );
    assert_eq!(fs::read_to_string(folder.join("letter")).unwrap(), wanted);
    assert_eq!(agents::send(&target, &people[0], &letter), Answer::Unsure);

    // A folder is named by its millisecond.
    std::thread::sleep(Duration::from_millis(2));
    let with_marked = store.keep(b"raw", &data, Some(b"marked")).unwrap();
    assert_eq!(with_marked.len(), 3);
    assert_eq!(with_marked[2].name, flow::MARKED);
    assert_eq!(
        (fs::read(&with_marked[2].path).unwrap(), mode(&with_marked[2].path)),
        (b"marked".to_vec(), 0o600)
    );

    let day = Duration::from_secs(24 * 3600);
    fs::create_dir(folder.join("home/sent/something-else")).unwrap();
    assert_eq!(store.clean(SystemTime::now() + day * 6).unwrap(), 0);
    let locked = |mode| fs::set_permissions(&kept, fs::Permissions::from_mode(mode)).unwrap();
    locked(0o000);
    assert!(store.clean(SystemTime::now() + day * 8).is_err(), "one that stays is told");
    assert!(!with_marked[0].path.exists() && kept.exists(), "and the other goes all the same");
    locked(0o700);
    assert_eq!(store.clean(SystemTime::now() + day * 8).unwrap(), 1);
    assert!(folder.join("home/sent/something-else").exists(), "only its own folders go");
}

/// A white page of the size of FRAME with one grey card on it, from 400, 300 to 700, 500.
fn card() -> Edges {
    let (wide, high) = (FRAME.width_px as usize, FRAME.height_px as usize);
    let mut rgba = vec![255_u8; wide * high * 4];
    for y in 600..1000 {
        for pixel in rgba[(y * wide + 800) * 4..(y * wide + 1400) * 4].as_chunks_mut::<4>().0 {
            pixel[..3].fill(120);
        }
    }
    let page = Picture::new(FRAME.width_px, FRAME.height_px, FRAME.scale, rgba).unwrap();
    Edges::find(&page)
}

fn with_edges(edges: &Edges) -> Flow {
    let mut flow = Flow::new(false, None, Memory::default());
    key(&mut flow);
    arrives(&mut flow);
    let picture = flow.picture();
    assert_eq!(flow.on(Input::Edges { picture, edges: edges.clone() }), []);
    flow
}

fn last(flow: &Flow) -> Rect {
    *flow.view().regions.last().expect("there is a region")
}

#[test]
fn an_edge_near_the_hand_catches_the_frame() {
    let edges = card();
    let mut flow = with_edges(&edges);
    let right = |flow: &Flow| last(flow).x + last(flow).width;
    flow.on(Input::Press { at: point(380.0, 280.0), near: 8.0 });
    let mut to = |x: f32, free: bool| {
        flow.on(Input::Drag { at: point(x, 420.0), free });
        right(&flow)
    };
    assert_eq!(to(690.0, false), 690.0, "too far");
    assert_eq!(to(696.0, false), 700.0, "it catches");
    assert_eq!(to(707.0, false), 700.0, "and holds longer than it catches");
    assert_eq!(to(696.0, true), 696.0, "not with Option held");
    assert_eq!(to(712.0, false), 712.0, "it lets go");
    flow.on(Input::Release { at: point(697.0, 497.0), free: false });
    let r = last(&flow);
    assert_eq!((r.x, r.y, r.x + r.width, r.y + r.height), (380.0, 280.0, 700.0, 500.0));

    // Pulled by one side only that side is caught; moved as a whole nothing is.
    enter(&mut flow, Instant::now());
    drag(&mut flow, point(700.0, 400.0), point(760.0, 410.0));
    assert_eq!((right(&flow), last(&flow).height), (760.0, 220.0));
    drag(&mut flow, point(760.0, 400.0), point(704.0, 410.0));
    assert_eq!(right(&flow), 700.0);
    drag(&mut flow, point(500.0, 400.0), point(497.0, 440.0));
    assert_eq!((last(&flow).x, last(&flow).y), (377.0, 320.0));

    // The edges of a picture from before catch nothing.
    let old = flow.picture();
    flow.on(Input::Escape);
    key(&mut flow);
    flow.on(Input::Edges { picture: old, edges });
    drag(&mut flow, point(380.0, 280.0), point(697.0, 497.0));
    assert_eq!(right(&flow), 697.0);
}

#[test]
fn one_click_makes_a_region() {
    let mut flow = with_edges(&card());
    let click = |flow: &mut Flow, x: f32, y: f32| drag(flow, point(x, y), point(x, y));
    let to_do = click(&mut flow, 600.0, 400.0);
    assert_eq!(last(&flow), Rect { x: 400.0, y: 300.0, width: 300.0, height: 200.0 });
    assert_eq!(opened(&to_do), Some((0, "")));
    assert!(to_do.contains(&Do::Landed(last(&flow))), "it lands as a dragged one: {to_do:?}");

    // With a comment open the click only closes it.
    click(&mut flow, 1000.0, 800.0);
    assert_eq!((flow.marks().len(), shown(&flow)), (1, None));
    // Around it is only the page, which is more than a quarter of the screen.
    click(&mut flow, 1000.0, 800.0);
    assert_eq!(last(&flow), Rect { x: 920.0, y: 752.0, width: 160.0, height: 96.0 });
    enter(&mut flow, Instant::now());
    click(&mut flow, 1499.0, 2.0);
    assert_eq!(
        last(&flow),
        Rect { x: 1340.0, y: 0.0, width: 160.0, height: 96.0 },
        "on the screen"
    );
    enter(&mut flow, Instant::now());
    flow.on(Input::Undo);
    assert_eq!(flow.marks().len(), 2, "taken back like any other");
    // A click with an unsteady hand is still a click.
    assert_eq!(opened(&drag(&mut flow, point(100.0, 600.0), point(104.0, 603.0))), Some((2, "")));
}

#[test]
fn a_click_that_closes_the_names_makes_no_region() {
    let mut flow = with_three(true);
    enter(&mut flow, Instant::now());
    flow.on(Input::Else { back: false });
    let nowhere = point(1000.0, 800.0);
    drag(&mut flow, nowhere, nowhere);
    assert_eq!((flow.marks().len(), flow.state()), (3, &State::Open));
}

/// Anna was told last, and a part of the screen is marked again, with no word on it.
fn wordless_after_anna(now: Instant) -> Flow {
    let mut flow = with_three(true);
    arrives(&mut flow);
    flow.on(there(vec![person("anna", "1a", true)]));
    enter(&mut flow, now);
    look_for(&mut flow, "anna");
    enter(&mut flow, now + Duration::from_secs(1));
    let to_do = enter(&mut flow, now + Duration::from_secs(2));
    flow.on(sent(sent_to(&to_do, "anna"), Answer::Taken));
    key(&mut flow);
    arrives(&mut flow);
    drag(&mut flow, point(700.0, 500.0), point(900.0, 620.0));
    flow
}

const MARKED: Rect = Rect { x: 700.0, y: 500.0, width: 200.0, height: 120.0 };

#[test]
fn without_a_word_the_bare_part_is_copied_and_nobody_is_told() {
    let now = Instant::now();
    let mut flow = wordless_after_anna(now);
    flow.on(Input::Text(" \n".into()));
    enter(&mut flow, now + Duration::from_secs(3));
    let button = flow.view().button.expect("the button stands");
    assert_eq!((button.next, button.crop), (Next::Go("Copy the bare picture".into()), MARKED));
    let to_do = enter(&mut flow, now + Duration::from_secs(4));
    let [Do::Finish { crop, marks }, Do::Leave { kept: Some(_) }] = &to_do[..] else {
        panic!("{to_do:?}")
    };
    assert_eq!((*crop, &marks[..]), (MARKED, &[][..]), "just that part, and nothing drawn on it");
    open_last(&mut flow);
    assert_eq!(flow.view().regions, [MARKED], "what was marked is still there to go on with");
}

#[test]
fn several_without_a_word_are_copied_as_the_box_around_them() {
    let now = Instant::now();
    let mut flow = wordless_after_anna(now);
    drag(&mut flow, point(1000.0, 700.0), point(1100.0, 800.0));
    enter(&mut flow, now + Duration::from_secs(3));
    let all = Rect { width: 400.0, height: 300.0, ..MARKED };
    let to_do = enter(&mut flow, now + Duration::from_secs(4));
    assert!(matches!(&to_do[..], [Do::Finish { crop, .. }, Do::Leave { .. }] if *crop == all));
}

#[test]
fn without_a_word_only_who_was_chosen_for_this_picture_is_told() {
    let now = Instant::now();
    let mut flow = wordless_after_anna(now);
    enter(&mut flow, now + Duration::from_secs(3));
    flow.on(Input::Else { back: false });
    assert_eq!(rows(&flow), ["anna <", "nobody"], "who was told last is one Enter away");
    flow.on(Input::Escape);
    assert_eq!(next(&flow), Next::Go("Copy the bare picture".into()), "a look is no word for it");
    flow.on(Input::Else { back: false });
    enter(&mut flow, now + Duration::from_secs(4));
    assert_eq!(next(&flow), Next::Go("Tell anna".into()));
    sent_to(&enter(&mut flow, now + Duration::from_secs(5)), "anna");

    key(&mut flow);
    arrives(&mut flow);
    drag(&mut flow, point(700.0, 500.0), point(900.0, 620.0));
    enter(&mut flow, now + Duration::from_secs(6));
    let to_do = enter(&mut flow, now + Duration::from_secs(7));
    assert!(
        matches!(to_do[..], [Do::Finish { .. }, Do::Leave { .. }]),
        "not for the next: {to_do:?}"
    );
}

#[test]
fn one_written_word_and_all_is_as_ever() {
    let now = Instant::now();
    let mut flow = wordless_after_anna(now);
    flow.on(Input::Text("wrong".into()));
    enter(&mut flow, now + Duration::from_secs(3));
    assert_eq!(next(&flow), Next::Go("Tell anna".into()));
    let to_do = enter(&mut flow, now + Duration::from_secs(4));
    sent_to(&to_do, "anna");
    let [Do::Finish { crop, marks }, ..] = &to_do[..] else { panic!("{to_do:?}") };
    assert_eq!(marks.len(), 1);
    assert!(crop.x < MARKED.x && crop.y < MARKED.y, "with some room around: {crop:?}");
}
