//! Writes the proof pictures into the folder named as the argument, then times the drawing.

mod page;

use marks::{
    Board, Inter, MARGIN, Mark, Origin, Picture, Point, Rect, frame_of, point, render, shapes,
    shapes_on_screen,
};
use std::f32::consts::TAU;
use std::hint::black_box;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

const ORIGIN: Origin = Origin { when: Some("23 December, 17:42"), program: Some("Browser") };

fn render_png(picture: &Picture, marks: &[Mark], crop: Rect) -> Vec<u8> {
    marks::render_png(picture, marks, crop, &ORIGIN, &Inter)
}

fn main() {
    let folder = std::env::args().nth(1).expect("name a folder for the pictures");
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder).unwrap();
    let save = |name: &str, bytes: &[u8]| {
        let path = folder.join(name);
        std::fs::write(&path, bytes).unwrap();
        println!("wrote {} ({} bytes)", path.display(), bytes.len());
    };

    save("shop-3x.png", &page::film(3.0).png());
    // It is kept as crates/nark/test/shop.png, with 144 dots to an inch.
    save("shop.png", &page::film(2.0).png());
    for scale in [1.0, 2.0] {
        let shop = page::shop(scale);
        let board = marked_page(&shop);
        save(
            &format!("page-{scale}x.png"),
            &render_png(&shop, board.marks(), shop.frame().bounds()),
        );
        if scale == 2.0 {
            save(
                "hide.png",
                &hide_close_up(
                    &shop,
                    &render(&shop, &shapes(board.marks(), shop.frame()), shop.frame().bounds()),
                )
                .png(),
            );
        }
    }
    let sheet = plain(1312.0, 900.0);
    save(
        "arrows.png",
        &render_png(&sheet, lengths_and_angles(&sheet).marks(), sheet.frame().bounds()),
    );
    let sheet = plain(900.0, 560.0);
    save("edges.png", &render_png(&sheet, at_the_edges(&sheet).marks(), sheet.frame().bounds()));
    regions(&save);
    time_fifty_marks();
}

fn region(board: &mut Board, [x, y, width, height]: [f32; 4], text: &str) {
    board.begin_region(point(x, y));
    board.drag(point(x + width, y + height));
    if board.end() {
        board.set_text(board.marks().len() - 1, text.to_string());
    }
}

const LONG: &str = "This list should be sorted by price, the dearest first, and the prices should \
    line up at the point. Größe, façade, señor and Łódź; a letter the font lacks, like 日, has its name.";

fn regions(save: &impl Fn(&str, &[u8])) {
    for scale in [1.0, 2.0] {
        let shop = page::shop(scale);
        let mut board = Board::new(*shop.frame());
        region(&mut board, [1122.0, 572.0, 120.0, 46.0], "Make this button bigger");
        region(&mut board, [715.0, 470.0, 84.0, 38.0], "This sum is wrong, it should be 54.00");
        region(&mut board, [892.0, 149.0, 352.0, 40.0], "Saturday is meant, not Friday");
        let crop = frame_of(board.marks(), MARGIN, board.frame());
        save(&format!("regions-{scale}x.png"), &render_png(&shop, board.marks(), crop));
        if scale == 2.0 {
            let screen = shapes_on_screen(board.marks(), board.frame(), Some(2));
            save("regions-screen.png", &render(&shop, &screen, shop.frame().bounds()).png());
            let mut board = Board::new(*shop.frame());
            region(&mut board, [1174.0, 300.0, 70.0, 42.0], "Hide this");
            let crop = frame_of(board.marks(), MARGIN, board.frame());
            save("regions-crop.png", &render_png(&shop, board.marks(), crop));
        }
    }

    let shop = page::shop(2.0);
    let all = shop.frame().bounds();
    let mut board = Board::new(*shop.frame());
    region(&mut board, [0.0, 0.0, 150.0, 60.0], "At the top left corner");
    region(&mut board, [1200.0, 0.0, 112.0, 50.0], "At the top right corner");
    region(&mut board, [0.0, 600.0, 180.0, 88.0], "At the bottom left corner");
    region(&mut board, [1232.0, 628.0, 80.0, 60.0], "At the bottom right corner");
    region(&mut board, [60.0, 222.0, 740.0, 200.0], LONG);
    region(&mut board, [860.0, 100.0, 20.0, 480.0], "Tall and thin");
    save("regions-edges.png", &render_png(&shop, board.marks(), all));

    let mut board = Board::new(*shop.frame());
    for i in 0..12 {
        let (column, row) = ((i % 4) as f32, (i / 4) as f32);
        let place = [40.0 + column * 330.0, 60.0 + row * 210.0, 200.0, 70.0];
        let text = ["Bigger", "This price is wrong, please look at it again", LONG][i % 3];
        region(&mut board, place, text);
    }
    save("regions-many.png", &render_png(&shop, board.marks(), all));

    let mut board = Board::new(*shop.frame());
    region(&mut board, [70.0, 210.0, 730.0, 220.0], "The whole table");
    region(&mut board, [600.0, 222.0, 60.0, 50.0], "Two?");
    region(&mut board, [720.0, 300.0, 76.0, 50.0], "Too dear");
    region(&mut board, [0.0, 0.0, 1312.0, 688.0], "All of it is too grey");
    save("regions-nested.png", &render_png(&shop, board.marks(), all));
}

fn arrow(board: &mut Board, tail: Point, head: Point) {
    board.begin_arrow(tail);
    board.drag(head);
    board.end();
}

fn hide(board: &mut Board, from: Point, to: Point) {
    board.begin_hide(from);
    board.drag(to);
    board.end();
}

fn marked_page(shop: &Picture) -> Board {
    let mut board = Board::new(*shop.frame());
    arrow(&mut board, point(924.0, 414.0), point(1106.0, 582.0));
    board.click_number(point(690.0, 489.0));
    hide(&mut board, point(1174.25, 300.25), point(1246.25, 341.75));
    board
}

/// What is covered, enlarged four times, before above after.
fn hide_close_up(before: &Picture, after: &Picture) -> Picture {
    const ZOOM: usize = 4;
    let (left, top, width, height) = (2300, 580, 230, 124);
    let row = before.frame().width_px as usize * 4;
    let mut rgba = Vec::new();
    for picture in [before, after] {
        for y in 0..height * ZOOM {
            for x in 0..width * ZOOM {
                let at = (top + y / ZOOM) * row + (left + x / ZOOM) * 4;
                rgba.extend_from_slice(&picture.rgba()[at..at + 4]);
            }
        }
    }
    Picture::new((width * ZOOM) as u32, (2 * height * ZOOM) as u32, 1.0, rgba).unwrap()
}

/// White on the left, dark on the right, at scale 2.
fn plain(width: f32, height: f32) -> Picture {
    let (w, h) = ((width * 2.0) as u32, (height * 2.0) as u32);
    let color = |i: u32| if i % w < w / 2 { [255, 255, 255, 255] } else { [58, 74, 82, 255] };
    Picture::new(w, h, 2.0, (0..w * h).flat_map(color).collect()).unwrap()
}

fn lengths_and_angles(sheet: &Picture) -> Board {
    let mut board = Board::new(*sheet.frame());
    for left in [0.0, 656.0] {
        let mut x = left + 100.0;
        for length in [8.0, 30.0, 60.0, 90.0] {
            arrow(&mut board, point(x, 60.0), point(x + length, 60.0));
            x += length.max(60.0) + 70.0;
        }
        let x = left + 60.0;
        arrow(&mut board, point(x, 140.0), point(x + 180.0, 140.0));
        arrow(&mut board, point(x + 260.0, 140.0), point(x + 540.0, 140.0));
        arrow(&mut board, point(x, 220.0), point(x + 540.0, 220.0));
        let centre = point(left + 328.0, 575.0);
        for i in 0..12 {
            let turn = TAU * i as f32 / 12.0;
            let way = point(turn.cos(), turn.sin());
            arrow(&mut board, centre + way * 290.0, centre + way * (120.0 + 6.0 * i as f32));
        }
    }
    board
}

fn at_the_edges(sheet: &Picture) -> Board {
    let mut board = Board::new(*sheet.frame());
    let (w, h) = (900.0, 560.0);
    let pairs = [
        (point(150.0, 120.0), point(0.0, 0.0)),
        (point(750.0, 120.0), point(w, 0.0)),
        (point(150.0, 440.0), point(0.0, h)),
        (point(750.0, 440.0), point(w, h)),
        (point(150.0, 280.0), point(0.0, 280.0)),
        (point(750.0, 280.0), point(w, 280.0)),
        (point(300.0, 110.0), point(300.0, 0.0)),
        (point(300.0, 450.0), point(300.0, h)),
        (point(400.0, 0.0), point(620.0, 2.0)),
        (point(620.0, h), point(400.0, h - 12.0)),
        (point(0.0, 200.0), point(8.0, 200.0)),
        (point(w, 360.0), point(w - 8.0, 360.0)),
        (point(0.0, 350.0), point(60.0, 370.0)),
        (point(240.0, 380.0), point(660.0, 180.0)),
    ];
    for (tail, head) in pairs {
        arrow(&mut board, tail, head);
    }
    board
}

fn time_fifty_marks() {
    let shop = page::shop(2.0);
    let mut board = Board::new(*shop.frame());
    for i in 0..50 {
        let at = point(60.0 + (i % 10) as f32 * 120.0, 60.0 + (i / 10) as f32 * 110.0);
        match i % 5 {
            0 => hide(&mut board, at, at + point(90.0, 40.0)),
            1 => board.click_number(at),
            _ => arrow(&mut board, at, point(1250.0 - at.x, 640.0 - at.y)),
        }
    }
    let marks = board.marks();
    let frame = shop.frame();
    let all = frame.bounds();
    assert_eq!(marks.len(), 50);
    println!("50 marks on {} x {} pixels, 60 runs:", frame.width_px, frame.height_px);
    time("the shapes alone", || drop(black_box(shapes(marks, frame))));
    time("the picture copied, no marks", || drop(black_box(render(&shop, &[], all))));
    time("the picture copied, 50 marks", || {
        drop(black_box(render(&shop, &shapes(marks, frame), all)))
    });
    time("the same as PNG", || drop(black_box(render_png(&shop, marks, all))));
    for count in [3, 10, 20, 50] {
        let mut board = Board::new(*frame);
        for i in 0..count {
            let at = [20.0 + (i % 10) as f32 * 128.0, 40.0 + (i / 10) as f32 * 130.0, 90.0, 50.0];
            region(&mut board, at, "This price is wrong, please look again");
        }
        let marks = board.marks();
        time(&format!("the shapes of {count} regions"), || drop(black_box(shapes(marks, frame))));
        let crop = frame_of(marks, MARGIN, frame);
        time("  their picture as PNG", || drop(black_box(render_png(&shop, marks, crop))));
    }
    if let Ok(load) = Command::new("uptime").output() {
        println!("load:{}", String::from_utf8_lossy(&load.stdout).trim_end());
    }
}

fn time(what: &str, mut run: impl FnMut()) {
    let mut took: Vec<f64> = (0..60)
        .map(|_| {
            let start = Instant::now();
            run();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    took.sort_by(f64::total_cmp);
    println!("  {what}: median {:.2} ms, 95 of 100 under {:.2} ms", took[30], took[56]);
}
