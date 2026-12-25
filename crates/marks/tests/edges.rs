use marks::edges::{Edges, Held, Moving};
use marks::{Picture, Point, Rect, Shape, Weight, point, render};
use std::hint::black_box;
use std::time::Instant;

const WIDE: f32 = 600.0;
const HIGH: f32 = 400.0;

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect { x, y, width, height }
}

fn plain(width: f32, height: f32, scale: f32, color: u32) -> Picture {
    let (w, h) = ((width * scale) as u32, (height * scale) as u32);
    let [_, r, g, b] = color.to_be_bytes();
    Picture::new(w, h, scale, [r, g, b, 255].repeat((w * h) as usize)).unwrap()
}

fn painted(picture: &Picture, list: &[Shape]) -> Picture {
    render(picture, list, picture.frame().bounds())
}

/// A filled box with round corners, as the difference of nothing and a line as wide as it is high.
fn filled(r: Rect, radius: f32, color: u32) -> Shape {
    let mut outline = Vec::new();
    let turns = [(r.x + r.width, r.y, -1.0, 1.0), (r.x + r.width, r.y + r.height, -1.0, -1.0)];
    let turns = turns.into_iter().chain([(r.x, r.y + r.height, 1.0, -1.0), (r.x, r.y, 1.0, 1.0)]);
    for (i, (x, y, in_x, in_y)) in turns.enumerate() {
        let centre = point(x + in_x * radius, y + in_y * radius);
        for step in 0..=12 {
            let turn = (i as f32 * 90.0 - 90.0 + step as f32 * 7.5).to_radians();
            outline.push(centre + point(turn.cos(), turn.sin()) * radius);
        }
    }
    Shape::Fill { outline, color }
}

fn text(at: Point, size: f32, words: &str, color: u32) -> Shape {
    let lines = words.lines().map(str::to_owned).collect();
    let line_height = size * 1.4;
    Shape::Lines { at, size, line_height, width: 500.0, lines, weight: Weight::Regular, color }
}

/// Whether no side of `a` is further than `by` from that of `b`.
fn near(a: Rect, b: Rect, by: f32) -> bool {
    let sides = |r: Rect| [r.x, r.y, r.x + r.width, r.y + r.height];
    sides(a).iter().zip(sides(b)).all(|(a, b)| (a - b).abs() <= by)
}

fn middle(r: Rect) -> Point {
    point(r.x + r.width / 2.0, r.y + r.height / 2.0)
}

#[test]
fn a_click_finds_the_box_under_it() {
    let own = rect(200.0, 120.0, 140.0, 40.0);
    let looks = [
        ("light", 0xFFFFFF, 0xE9EDED, 0.0),
        ("dark", 0x1D2021, 0x282828, 0.0),
        ("a colour", 0xFFFFFF, 0x2E6A5A, 6.0),
        ("round", 0xF6F6F6, 0x0A60FF, 12.0),
        ("a pill", 0xFFFFFF, 0x333333, 20.0),
    ];
    let small = rect(300.0, 250.0, 52.0, 22.0);
    for scale in [1.0, 2.0] {
        for (name, ground, color, radius) in looks {
            let list = [
                filled(own, radius, color),
                text(point(225.0, 130.0), 14.0, "Print label", ground),
                filled(small, radius.min(11.0), color),
            ];
            let edges = Edges::find(&painted(&plain(WIDE, HIGH, scale, ground), &list));
            for at in [middle(own), point(206.0, 140.0), point(330.0, 150.0)] {
                let found = edges.box_at(at);
                let is_it = found.is_some_and(|found| near(found, own, 1.0));
                assert!(is_it, "{name}, scale {scale}, {at:?}: {found:?}");
            }
            let found = edges.box_at(point(310.0, 261.0));
            assert!(found.is_some_and(|f| near(f, small, 1.0)), "{name}, {scale}: {found:?}");
            assert_eq!(edges.box_at(point(100.0, 300.0)), None, "{name}, scale {scale}");
        }
    }
}

#[test]
fn colours_that_are_equally_bright_have_an_edge_between_them() {
    let own = rect(200.0, 120.0, 140.0, 40.0);
    for (ground, color) in [(0x9A9A9A, 0xFE8019), (0x777777, 0x0A60FF + 0x2A0000)] {
        let list = [filled(own, 6.0, color)];
        let edges = Edges::find(&painted(&plain(WIDE, HIGH, 2.0, ground), &list));
        let found = edges.box_at(middle(own));
        assert!(found.is_some_and(|f| near(f, own, 1.0)), "{color:06x} on {ground:06x}: {found:?}");
    }
}

#[test]
fn a_border_of_one_pixel_is_a_box_and_belongs_to_it() {
    for (scale, color) in [(2.0, 0xDDDDDD), (2.0, 0xEEEEEE), (1.0, 0xDDDDDD)] {
        let own = rect(100.0, 80.0, 220.0, 90.0);
        let pixel = 1.0 / scale;
        let inner =
            rect(own.x + pixel, own.y + pixel, own.width - 2.0 * pixel, own.height - 2.0 * pixel);
        let list =
            [Shape::Block { rect: own, color }, Shape::Block { rect: inner, color: 0xFFFFFF }];
        let edges = Edges::find(&painted(&plain(WIDE, HIGH, scale, 0xFFFFFF), &list));
        assert_eq!(edges.box_at(middle(own)), Some(own), "scale {scale}, {color:06x}");
    }
}

#[test]
fn the_smallest_box_counts_and_never_the_whole_picture() {
    let (window, card) = (rect(20.0, 20.0, 560.0, 360.0), rect(60.0, 60.0, 300.0, 240.0));
    let (button, tick) = (rect(80.0, 240.0, 100.0, 34.0), rect(80.0, 80.0, 14.0, 14.0));
    let row_line = |y: f32| Shape::Block { rect: rect(80.0, y, 260.0, 1.0), color: 0xDDE3E4 };
    let list = [
        filled(window, 10.0, 0xE9EDED),
        filled(card, 10.0, 0xFFFFFF),
        row_line(120.0),
        row_line(160.0),
        filled(button, 6.0, 0x2E6A5A),
        filled(tick, 0.0, 0x333333),
    ];
    let edges = Edges::find(&painted(&plain(WIDE, HIGH, 2.0, 0x23313A), &list));
    let found = |x, y| edges.box_at(point(x, y)).unwrap();
    assert!(near(found(130.0, 257.0), button, 1.0), "{:?}", found(130.0, 257.0));
    assert!(
        near(found(300.0, 200.0), rect(60.0, 160.0, 300.0, 140.0), 1.0),
        "{:?}",
        found(300.0, 200.0)
    );
    // A row between two lines goes from side to side of its card.
    assert!(
        near(found(200.0, 140.0), rect(60.0, 120.0, 300.0, 41.0), 1.0),
        "{:?}",
        found(200.0, 140.0)
    );
    // The tick is too small to be meant.
    assert!(found(87.0, 87.0).width > 200.0);
    assert!(near(found(450.0, 200.0), window, 1.0), "{:?}", found(450.0, 200.0));
    assert_eq!(edges.box_at(point(10.0, 10.0)), None);

    // Right above the card is not in it.
    assert!(near(found(200.0, 50.0), window, 1.0), "{:?}", found(200.0, 50.0));

    // The lines of a list may begin far in, but two fields make no row of the gap between them.
    let list = [
        Shape::Block { rect: card, color: 0xFFFFFF },
        Shape::Block { rect: rect(132.0, 100.0, 228.0, 1.0), color: 0xDDE3E4 },
        Shape::Block { rect: rect(132.0, 140.0, 228.0, 1.0), color: 0xDDE3E4 },
        Shape::Block { rect: rect(80.0, 180.0, 260.0, 30.0), color: 0xEDEDED },
        Shape::Block { rect: rect(80.0, 240.0, 260.0, 30.0), color: 0xEDEDED },
    ];
    let edges = Edges::find(&painted(&plain(WIDE, HIGH, 2.0, 0xCCCCCC), &list));
    assert_eq!(edges.box_at(point(200.0, 120.0)), Some(rect(60.0, 100.0, 300.0, 41.0)));
    assert_eq!(edges.box_at(point(200.0, 190.0)), Some(rect(80.0, 180.0, 260.0, 30.0)));
    assert_eq!(edges.box_at(point(200.0, 225.0)), Some(rect(60.0, 140.0, 300.0, 160.0)));

    // A bar over the whole width, and the rows of a list that ends with the picture.
    let list = [
        Shape::Block { rect: rect(0.0, 0.0, WIDE, 30.0), color: 0x23313A },
        Shape::Block { rect: rect(400.0, 30.0, 200.0, HIGH - 30.0), color: 0x282828 },
        Shape::Block { rect: rect(420.0, 100.0, 180.0, 1.0), color: 0x4C4846 },
        Shape::Block { rect: rect(420.0, 150.0, 180.0, 1.0), color: 0x4C4846 },
    ];
    let edges = Edges::find(&painted(&plain(WIDE, HIGH, 2.0, 0xFFFFFF), &list));
    assert_eq!(edges.box_at(point(300.0, 10.0)), Some(rect(0.0, 0.0, WIDE, 30.0)));
    assert_eq!(edges.box_at(point(500.0, 120.0)), Some(rect(400.0, 100.0, 200.0, 51.0)));

    let nearly_all = rect(2.0, 2.0, WIDE - 4.0, HIGH - 4.0);
    let list = [Shape::Block { rect: nearly_all, color: 0xFFFFFF }];
    let edges = Edges::find(&painted(&plain(WIDE, HIGH, 2.0, 0x23313A), &list));
    assert_eq!(edges.box_at(point(300.0, 200.0)), None);
}

const RIGHT: Moving = Moving { x: 1, y: 0 };

#[test]
fn a_side_is_caught_within_6_points_and_let_go_after_9() {
    let own = rect(200.0, 120.0, 140.0, 80.0);
    let list = [Shape::Block { rect: own, color: 0x333333 }];
    let edges = Edges::find(&painted(&plain(WIDE, HIGH, 2.0, 0xFFFFFF), &list));
    let to = |right: f32| rect(190.0, 125.0, right - 190.0, 70.0);
    let right_of = |r: Rect| r.x + r.width;

    let (mut held, mut seen) = (Held::default(), Vec::new());
    for right in (320..=360).chain((320..360).rev()) {
        let (frame, now) = edges.catch(to(right as f32), RIGHT, held);
        assert_eq!((frame.x, frame.y, frame.height), (190.0, 125.0, 70.0));
        assert_eq!(now.x.is_some(), right_of(frame) == 340.0);
        assert!(now.x.is_some() || right_of(frame) == right as f32);
        seen.push(now.x.is_some());
        held = now;
    }
    let count = |part: &[bool]| part.iter().filter(|caught| **caught).count();
    let (out, back) = seen.split_at(41);
    // Outwards from 334 to 349, back from 346 to 331.
    assert_eq!((count(out), out[14], out[13]), (16, true, false));
    assert_eq!((count(back), back[13], back[12]), (16, true, false));

    // Both sides of a corner, and only those that move.
    let near_corner = rect(196.0, 117.0, 100.0, 60.0);
    let corner = edges.catch(near_corner, Moving { x: -1, y: -1 }, Held::default());
    assert_eq!(corner.0, Rect::between(point(200.0, 120.0), point(296.0, 177.0)));
    assert_eq!(edges.catch(near_corner, Moving::default(), Held::default()).0, near_corner);
}

#[test]
fn an_edge_counts_only_beside_a_good_part_of_the_side() {
    let list = [Shape::Block { rect: rect(200.0, 120.0, 140.0, 80.0), color: 0x333333 }];
    let edges = Edges::find(&painted(&plain(WIDE, HIGH, 2.0, 0xFFFFFF), &list));
    let caught = |y: f32, height: f32| {
        edges.catch(rect(100.0, y, 237.0, height), RIGHT, Held::default()).1.x.is_some()
    };
    assert!(caught(120.0, 80.0) && caught(130.0, 30.0) && caught(100.0, 150.0));
    assert!(!caught(60.0, 200.0), "80 of 200 points are no good part");
    assert!(!caught(190.0, 100.0), "10 of 100 points are no good part");
    assert!(!caught(130.0, 12.0), "so small a frame is only just begun");
}

#[test]
fn letters_do_not_catch_and_are_no_box() {
    let words = "The bill llllll fits HHH ill\nLittle Elli tells title FEELT\nIt is all still there, till it falls";
    for (size, frame_high) in
        [(13.0, 18.0), (15.0, 20.0), (15.0, 40.0), (18.0, 24.0), (18.0, 60.0), (26.0, 32.0)]
    {
        for (ground, color) in [(0xFFFFFF, 0x23313A), (0x1D2021, 0xFBF1C7)] {
            let list = [text(point(60.0, 80.0), size, words, color)];
            let edges = Edges::find(&painted(&plain(WIDE, HIGH, 2.0, ground), &list));
            let mut held = Held::default();
            for right in 80..400 {
                let frame = rect(50.0, 82.0, right as f32 - 50.0, frame_high);
                let (now, holds) = edges.catch(frame, Moving { x: 1, y: 1 }, held);
                assert_eq!(now, frame, "size {size}: {holds:?}");
                held = holds;
                assert_eq!(edges.box_at(point(right as f32, 92.0)), None, "size {size} at {right}");
            }
        }
    }
}

/// Soft blobs with grain over them, like a photo.
fn photo(width: u32, height: u32, scale: f32) -> Picture {
    let mut seed = 7_u32;
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let grain = (seed >> 27) as f32 - 16.0;
            let (x, y) = (x as f32 / 90.0, y as f32 / 70.0);
            let light = 128.0 + 70.0 * (x + (y * 1.3).sin()).sin() * (y * 0.8 + x * 0.3).cos();
            let grey = (light + grain).clamp(0.0, 255.0) as u8;
            rgba.extend_from_slice(&[grey, grey, grey, 255]);
        }
    }
    Picture::new(width, height, scale, rgba).unwrap()
}

#[test]
fn a_photo_has_no_edges_but_the_button_on_it_has() {
    for scale in [1.0, 2.0] {
        let edges = Edges::find(&photo(1200, 800, scale));
        let count = edges.level().len() + edges.upright().len();
        assert!(count < 40, "{count} edges in noise at scale {scale}");
        assert_eq!(edges.box_at(point(300.0, 200.0)), None);
    }
    let photo = photo(1200, 800, 2.0);
    let own = rect(200.0, 120.0, 140.0, 40.0);
    let edges = Edges::find(&painted(&photo, &[filled(own, 8.0, 0xFFFFFF)]));
    let found = edges.box_at(middle(own));
    assert!(found.is_some_and(|found| near(found, own, 1.0)), "{found:?}");
}

#[test]
fn it_is_quick_enough() {
    let words = "It is all still there, till it falls\n".repeat(40);
    let mut list = Vec::new();
    for column in 0..6 {
        let x = 20.0 + column as f32 * 290.0;
        list.push(filled(rect(x, 20.0, 270.0, 1120.0), 10.0, 0xF4F4F4));
        list.push(text(point(x + 10.0, 30.0), 14.0, &words, 0x23313A));
    }
    let page = painted(&plain(1800.0, 1169.0, 2.0, 0xFFFFFF), &list);
    for (name, picture) in [("a page full of words", page), ("a photo", photo(3600, 2338, 2.0))] {
        let time = |runs: usize, run: &mut dyn FnMut()| {
            let mut took: Vec<f64> = (0..runs)
                .map(|_| {
                    let began = Instant::now();
                    run();
                    began.elapsed().as_secs_f64() * 1000.0
                })
                .collect();
            took.sort_by(f64::total_cmp);
            (took[runs / 2], took[runs * 95 / 100], took[0])
        };
        let edges = Edges::find(&picture);
        let found = time(5, &mut || drop(black_box(Edges::find(&picture))));
        // One look at every byte, each after the one before: what this machine does with this build.
        let look = time(5, &mut || {
            let mixed =
                |sum: u64, &byte: &u8| (sum ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3);
            black_box(picture.rgba().iter().fold(0xCBF2_9CE4_8422_2325, mixed));
        });
        let mut at = 0.0;
        let caught = time(2000, &mut || {
            at = (at + 0.37) % 900.0;
            let frame = rect(300.0, 200.0, 60.0 + at, 40.0 + at * 0.8);
            black_box(edges.catch(frame, Moving { x: 1, y: 1 }, Held::default()));
        });
        let clicked = time(200, &mut || {
            at = (at + 17.3) % 1000.0;
            black_box(edges.box_at(point(400.0 + at, 100.0 + at)));
        });
        println!(
            "{name}, {} edges: found in {found:.1?} ms, caught in {:.1?} and {:.1?} us, a click {clicked:.2?} ms (middle, 95th)",
            edges.level().len() + edges.upright().len(),
            caught.0 * 1000.0,
            caught.1 * 1000.0,
        );
        // The fastest of each, since a busy machine only ever adds. Without optimising it is about
        // eleven looks, and with it fewer.
        assert!(found.2 < 20.0 * look.2, "{found:?} for the edges, {look:?} for a look");
        assert!(caught.0 < look.0 / 100_000.0, "{caught:?} for one step, {look:?} for a look");
    }
}
