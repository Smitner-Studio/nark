//! `edges IN.png SCALE OUT.png [X,Y ...]` draws what `marks::edges` finds in a picture. Level edges
//! are red, upright ones blue, and the box a click at each X,Y would mark is green, a click that
//! finds nothing black. `edges --wrong FOLDER` draws the three things it cannot do.

use marks::edges::{Edges, Line};
use marks::{Picture, Point, Rect, Shape, Weight, point, render};
use std::time::Instant;

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    match &words[..] {
        [wrong, folder] if wrong == "--wrong" => {
            for (name, (picture, clicks)) in [
                ("small-circles", small_circles()),
                ("too-faint", too_faint()),
                ("without-a-box", without_a_box()),
            ] {
                draw(&picture, &clicks, &format!("{folder}/edges-wrong-{name}.png"));
            }
        }
        [from, scale, to, clicks @ ..] => {
            let number = |text: &str| text.parse::<f32>().expect("a number");
            let click = |text: &String| {
                let (x, y) = text.split_once(',').expect("a click is X,Y");
                point(number(x), number(y))
            };
            let clicks: Vec<Point> = clicks.iter().map(click).collect();
            draw(&read(from, number(scale)), &clicks, to);
        }
        _ => panic!("edges IN.png SCALE OUT.png [X,Y ...] | edges --wrong FOLDER"),
    }
}

fn draw(picture: &Picture, clicks: &[Point], to: &str) {
    let began = Instant::now();
    let edges = Edges::find(picture);
    let took = began.elapsed();
    let line = |line: &Line, is_level: bool| {
        let (across, along) = (line.high - line.low + 1.5, line.to - line.from);
        let (at, from) = (line.low - 0.75, line.from);
        let (rect, color) = if is_level {
            (Rect { x: from, y: at, width: along, height: across }, 0xE0004D)
        } else {
            (Rect { x: at, y: from, width: across, height: along }, 0x0077FF)
        };
        Shape::Block { rect, color }
    };
    let mut list: Vec<Shape> = edges.level().iter().map(|l| line(l, true)).collect();
    list.extend(edges.upright().iter().map(|l| line(l, false)));
    for at in clicks {
        let found = edges.box_at(*at);
        println!("{}, {}: {found:?}", at.x, at.y);
        let color = if found.is_some() { 0x00A03C } else { 0x000000 };
        let rect = Rect { x: at.x - 3.0, y: at.y - 3.0, width: 6.0, height: 6.0 };
        list.push(Shape::Block { rect, color });
        if let Some(rect) = found {
            list.push(Shape::Frame { rect, radius: 0.0, width: 3.0, color: 0x00C04A });
        }
    }
    let count = edges.level().len() + edges.upright().len();
    println!("{to}: {count} edges in {took:.1?}");
    std::fs::write(to, render(picture, &list, picture.frame().bounds()).png()).unwrap();
}

/// A card on a grey ground, with `list` on it.
fn card(list: Vec<Shape>) -> Picture {
    let ground = [0xE9, 0xED, 0xED, 255].repeat(1000 * 440);
    let ground = Picture::new(1000, 440, 2.0, ground).unwrap();
    let rect = Rect { x: 20.0, y: 20.0, width: 460.0, height: 180.0 };
    let all = [vec![Shape::Block { rect, color: 0xFFFFFF }], list].concat();
    render(&ground, &all, ground.frame().bounds())
}

fn words(x: f32, y: f32, text: &str) -> Shape {
    Shape::Lines {
        at: point(x, y),
        size: 14.0,
        line_height: 20.0,
        width: 400.0,
        lines: text.lines().map(str::to_owned).collect(),
        weight: Weight::Regular,
        color: 0x23313A,
    }
}

/// A circle less than about 32 points wide has no straight piece long enough on any side.
fn small_circles() -> (Picture, Vec<Point>) {
    let circle = |x: f32, radius: f32| {
        let turn = |step: i32| (step as f32 * 5.0).to_radians();
        let at = |step| point(x + radius * turn(step).cos(), 110.0 + radius * turn(step).sin());
        Shape::Fill { outline: (0..72).map(at).collect(), color: 0x0A60FF }
    };
    let picture = card(vec![circle(100.0, 12.0), circle(230.0, 15.0), circle(360.0, 24.0)]);
    (picture, vec![point(100.0, 110.0), point(230.0, 110.0), point(360.0, 110.0)])
}

/// A field that is only 4 of 255 darker than its card is not seen, one of 8 is.
fn too_faint() -> (Picture, Vec<Point>) {
    let field = |x: f32, color: u32| Shape::Block {
        rect: Rect { x, y: 90.0, width: 140.0, height: 40.0 },
        color,
    };
    let picture = card(vec![field(70.0, 0xFBFBFB), field(280.0, 0xF7F7F7)]);
    (picture, vec![point(140.0, 110.0), point(350.0, 110.0)])
}

/// Words without a box around them give the box they stand in, and a dashed line is none.
fn without_a_box() -> (Picture, Vec<Point>) {
    let mut list =
        vec![words(50.0, 50.0, "Please pack the milk jug twice.\nThe last one came broken.")];
    let dash = |x: f32, y: f32, width: f32, height: f32| Shape::Block {
        rect: Rect { x, y, width, height },
        color: 0x66747C,
    };
    for i in 0..15 {
        let x = 300.0 + i as f32 * 10.0;
        list.extend([dash(x, 50.0, 5.0, 1.0), dash(x, 169.0, 5.0, 1.0)]);
    }
    for i in 0..12 {
        let y = 50.0 + i as f32 * 10.0;
        list.extend([dash(300.0, y, 1.0, 5.0), dash(444.0, y, 1.0, 5.0)]);
    }
    list.push(words(330.0, 100.0, "Drop it here"));
    (card(list), vec![point(120.0, 70.0), point(370.0, 140.0)])
}

fn read(path: &str, scale: f32) -> Picture {
    let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().unwrap();
    let mut rgba = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut rgba).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba, "a picture without colours");
    Picture::new(info.width, info.height, scale, rgba).unwrap()
}
