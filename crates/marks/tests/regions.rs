use marks::{
    ACCENT, Board, Frame, INK, MARGIN, Mark, Origin, Part, Picture, Point, Rect, Shape, TOLERANCE,
    bare_frame_of, frame_of, point, render, shapes, shapes_on_screen,
};

const FRAME: Frame = Frame { width_px: 1312, height_px: 688, scale: 1.0 };
const LONG: &str = "This list should be sorted by price, the dearest first, and the prices should \
    line up at the point, as they do on the paper list.";

fn region(board: &mut Board, rect: Rect, text: &str) -> usize {
    board.begin_region(point(rect.x, rect.y));
    board.drag(point(rect.x + rect.width, rect.y + rect.height));
    assert!(board.end());
    let index = board.marks().len() - 1;
    board.set_text(index, text.to_string());
    index
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect { x, y, width, height }
}

fn rect_of(mark: &Mark) -> Rect {
    match mark {
        Mark::Region { rect, .. } => *rect,
        other => panic!("{other:?}"),
    }
}

fn text_of(mark: &Mark) -> &str {
    match mark {
        Mark::Region { text, .. } => text,
        other => panic!("{other:?}"),
    }
}

#[test]
fn nothing_unseen_turns_a_comment_round() {
    let mut board = Board::new(FRAME);
    let pasted = "\u{202E}54.00\u{202C} \u{2067}שלום\u{2069} 👨\u{200D}👩\u{200D}👧";
    let index = region(&mut board, rect(100.0, 100.0, 80.0, 40.0), pasted);
    let wanted = "54.00 שלום 👨\u{200D}👩\u{200D}👧";
    assert_eq!(text_of(&board.marks()[index]), wanted, "and a family stays a family");
    board.set_text(index, "Was\u{200F} 45.00 - 54.00\u{200E}\u{61C}".into());
    assert_eq!(text_of(&board.marks()[index]), "Was 45.00 - 54.00", "not 54.00 - 45.00");
}

#[test]
fn typing_in_one_comment_is_one_step() {
    let mut board = Board::new(FRAME);
    let first = region(&mut board, rect(100.0, 100.0, 80.0, 40.0), "");
    for text in ["M", "Mo", "More"] {
        assert!(board.set_text(first, text.into()));
    }
    let second = region(&mut board, rect(400.0, 100.0, 80.0, 40.0), "");
    assert!(board.set_text(second, "Less".into()));
    assert!(board.set_text(first, "More!".into()));
    board.end_text();
    assert!(board.set_text(first, "More!!".into()));

    let texts = |board: &Board| {
        let texts: Vec<_> = board.marks().iter().map(|mark| text_of(mark).to_string()).collect();
        texts.join("|")
    };
    let steps = ["More!|Less", "More|Less", "More|", "More", "", ""];
    for want in steps {
        assert!(board.undo());
        assert_eq!(texts(&board), want);
    }
    assert!(board.marks().is_empty() && !board.undo());
    while board.redo() {}
    assert_eq!(texts(&board), "More!!|Less");
}

#[test]
fn a_region_is_pulled_by_an_edge_or_corner_and_moved_whole() {
    let mut board = Board::new(FRAME);
    region(&mut board, rect(300.0, 200.0, 200.0, 100.0), "Here");
    let mut drag = |from: Point, to: Point| {
        let pick = board.pick(from, TOLERANCE).unwrap();
        board.begin_move(pick, from);
        board.drag(to);
        assert!(board.end());
        (pick.part, rect_of(&board.marks()[0]))
    };
    let (part, now) = drag(point(505.0, 250.0), point(605.0, 290.0));
    assert_eq!((part, now), (Part::Edge { x: 1, y: 0 }, rect(300.0, 200.0, 300.0, 100.0)));
    let (part, now) = drag(point(300.0, 200.0), point(280.0, 170.0));
    assert_eq!((part, now), (Part::Edge { x: -1, y: -1 }, rect(280.0, 170.0, 320.0, 130.0)));
    let (part, now) = drag(point(440.0, 235.0), point(-900.0, 245.0));
    assert_eq!((part, now), (Part::Whole, rect(0.0, 180.0, 320.0, 130.0)));

    assert_eq!(board.pick(point(700.0, 600.0), TOLERANCE), None);

    // A line, as under a word, is meant and gets room. What is short both ways is not.
    board.begin_region(point(700.0, 500.0));
    board.drag(point(707.0, 600.0));
    assert!(board.end());
    assert_eq!(rect_of(&board.marks()[1]), rect(699.5, 500.0, 8.0, 100.0));
    board.begin_region(point(900.0, 500.0));
    board.drag(point(907.0, 506.0));
    assert!(!board.end());
    assert_eq!(board.marks().len(), 2);
}

#[test]
fn a_region_in_a_region_can_be_taken() {
    let mut board = Board::new(FRAME);
    let small = region(&mut board, rect(500.0, 300.0, 60.0, 60.0), "");
    let large = region(&mut board, rect(200.0, 100.0, 800.0, 500.0), "");
    let index = |p| board.pick(p, TOLERANCE).unwrap().index;
    assert_eq!(index(point(530.0, 330.0)), small);
    assert_eq!(index(point(500.0, 330.0)), small);
    assert_eq!(index(point(300.0, 500.0)), large);
}

/// The plates of all numbers, by what stands on them.
fn plates(list: &[Shape]) -> Vec<(String, Vec<Point>, u32)> {
    let pairs = list.windows(2).filter_map(|pair| match pair {
        [Shape::Fill { outline, color }, Shape::Text { text, .. }] => {
            Some((text.clone(), outline.clone(), *color))
        }
        _ => None,
    });
    pairs.collect()
}

#[test]
fn the_number_lies_in_a_large_region_and_beside_a_small_one() {
    let (right, bottom) = (FRAME.width(), FRAME.height());
    for (width, height) in [(8.0, 8.0), (300.0, 59.0), (59.0, 300.0), (60.0, 60.0), (400.0, 90.0)] {
        for (x, y) in [(200.0, 100.0), (0.0, 0.0), (right - width, bottom - height)] {
            let own = rect(x, y, width, height);
            let mut board = Board::new(FRAME);
            region(&mut board, own, "");
            let list = shapes(board.marks(), &FRAME);
            let (_, plate, _) = &plates(&list)[0];
            let within = |p: &Point| own.contains(*p);
            let is_large = width >= 60.0 && height >= 60.0;
            assert_eq!(plate.iter().all(within), is_large, "{own:?}: {plate:?}");
            assert_eq!(plate.iter().any(within), is_large, "{own:?}: {plate:?}");
            assert!(plate.iter().all(|p| FRAME.bounds().contains(*p)), "{own:?}: {plate:?}");
            if x == 200.0 && !is_large {
                assert!(plate.iter().all(|p| p.x < x), "it is not at the left");
            }
        }
    }
}

#[test]
fn on_the_screen_one_region_is_active_and_none_has_its_number() {
    let mut board = Board::new(FRAME);
    let first = region(&mut board, rect(100.0, 100.0, 200.0, 200.0), "");
    region(&mut board, rect(110.0, 110.0, 200.0, 200.0), "");
    let marks = board.marks();
    let lit = |list: &[Shape]| -> Vec<bool> {
        let colors = list.iter().filter_map(|shape| match shape {
            Shape::Frame { color, .. } if *color != INK => Some(*color == ACCENT),
            _ => None,
        });
        colors.collect()
    };
    for (active, wanted) in [(None, [false, false]), (Some(first), [false, true])] {
        let list = shapes_on_screen(marks, &FRAME, active);
        assert_eq!((lit(&list), plates(&list)), (wanted.to_vec(), vec![]), "the active one last");
    }
    let out = shapes(marks, &FRAME);
    assert_eq!(lit(&out), [true, true], "in the picture that goes out all are the same");
    let numbers: Vec<_> = plates(&out).into_iter().map(|(n, _, color)| (n, color)).collect();
    assert_eq!(numbers, [("1".into(), ACCENT), ("2".into(), ACCENT)]);
}

#[test]
fn the_comments_stand_beside_an_untouched_picture() {
    let rgba = (0..600 * 400_u32).flat_map(|i| [i as u8, (i / 600) as u8, 90, 255]);
    let picture = Picture::new(600, 400, 2.0, rgba.collect()).unwrap();
    let origin = Origin { when: Some("Today"), program: None };
    for text in ["Bigger", &LONG.repeat(6)] {
        let mut board = Board::new(*picture.frame());
        region(&mut board, rect(100.0, 60.0, 60.0, 40.0), text);
        let crop = frame_of(board.marks(), 40.0, picture.frame());
        let alone = render(&picture, &shapes(board.marks(), picture.frame()), crop);
        let (width, height, pixels) =
            decoded(&marks::render_png(&picture, board.marks(), crop, &origin, &marks::Inter));
        let (wide, high) = (alone.frame().width_px as usize, alone.frame().height_px as usize);
        assert!(width > wide + 400 && (text == "Bigger" || height > high), "{width} {height}");
        let ground = pixels[(width - 1) * 4..width * 4].to_vec();
        for (y, line) in pixels.chunks_exact(width * 4).enumerate() {
            let (left, right) = line.split_at(wide * 4);
            if y < high {
                assert!(left == &alone.rgba()[y * wide * 4..(y + 1) * wide * 4], "row {y}");
            } else {
                assert!(left.as_chunks::<4>().0.iter().all(|p| ground == p), "row {y}");
            }
            let edge = y < 16 || y >= height - 16;
            assert!(
                !edge || right.as_chunks::<4>().0.iter().all(|p| ground == p),
                "row {y} is cut"
            );
        }
    }
}

/// Our own hand is the one for a system that has no other.
#[test]
fn a_letter_our_font_lacks_is_written_by_its_name() {
    let picture = Picture::new(600, 400, 2.0, vec![255; 600 * 400 * 4]).unwrap();
    let with = |text: &str| {
        let mut board = Board::new(*picture.frame());
        region(&mut board, rect(100.0, 60.0, 60.0, 40.0), text);
        let all = picture.frame().bounds();
        marks::render_png(&picture, board.marks(), all, &Origin::default(), &marks::Inter)
    };
    assert!(with("Łódź") != with(""), "nothing is written at all");
    assert!(with("A 日, please") == with("A ‹U+65E5›, please"));
}

fn decoded(png: &[u8]) -> (usize, usize, Vec<u8>) {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    (info.width as usize, info.height as usize, pixels)
}

#[test]
fn the_crop_is_a_part_of_the_whole_and_cuts_no_mark() {
    for scale in [1.0, 2.0] {
        let frame = Frame { width_px: 1200, height_px: 800, scale };
        let rgba = (0..1200 * 800_u32).flat_map(|i| [i as u8, (i / 1200) as u8, 90, 255]);
        let picture = Picture::new(1200, 800, scale, rgba.collect()).unwrap();
        let mut board = Board::new(frame);
        region(&mut board, rect(300.25, 60.0, 30.0, 30.0), LONG);
        board.begin_hide(point(280.0, 150.5));
        board.drag(point(400.0, 180.0));
        board.end();
        let crop = frame_of(board.marks(), 20.0, &frame);
        assert!(crop.width < frame.width() && crop.height < frame.height());

        let list = shapes(board.marks(), &frame);
        let whole = render(&picture, &list, frame.bounds());
        let part = render(&picture, &list, crop);
        let (left, top) = ((crop.x * scale) as usize, (crop.y * scale) as usize);
        let wide = part.frame().width_px as usize * 4;
        assert_eq!(wide, (crop.width * scale) as usize * 4);
        for (y, line) in part.rgba().chunks_exact(wide).enumerate() {
            let start = ((top + y) * 1200 + left) * 4;
            let same = line.iter().zip(&whole.rgba()[start..start + wide]);
            let most = same.map(|(a, b)| a.abs_diff(*b)).max().unwrap();
            assert!(most <= 40, "row {y} differs by {most}");
        }
    }
    let mut board = Board::new(FRAME);
    assert_eq!(frame_of(board.marks(), MARGIN, &FRAME), FRAME.bounds());
    region(&mut board, rect(600.0, 300.0, 100.0, 50.0), "");
    assert_eq!(frame_of(board.marks(), MARGIN, &FRAME), rect(440.0, 140.0, 420.0, 370.0));
}

#[test]
fn a_bare_crop_is_the_marked_pixels_and_no_other() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let frame = Frame { width_px: 3840, height_px: 2160, scale };
        let of_pixels = |[x, y, w, h]: [f32; 4]| rect(x / scale, y / scale, w / scale, h / scale);
        for at in (0..700).map(|i| i as f32) {
            let mut board = Board::new(frame);
            region(&mut board, of_pixels([at + 3.0, at + 7.0, 126.0, 87.0]), "");
            region(&mut board, of_pixels([at + 203.0, at + 107.0, 51.0, 33.0]), "");
            let crop = bare_frame_of(board.marks(), &frame).unwrap();
            let pixels = [crop.x, crop.y, crop.width, crop.height].map(|v| (v * scale).round());
            assert_eq!(pixels, [at + 3.0, at + 7.0, 251.0, 133.0], "at a scale of {scale}");
        }
    }
    assert_eq!(bare_frame_of(&[], &FRAME), None);
}

#[test]
fn a_bare_picture_holds_what_was_there() {
    let rgba = (0..500 * 400_u32).flat_map(|i| [i as u8, (i / 500) as u8, 90, 255]);
    let picture = Picture::new(500, 400, 1.25, rgba.collect()).unwrap();
    let mut board = Board::new(*picture.frame());
    region(&mut board, rect(126.0 / 1.25, 51.0 / 1.25, 63.0 / 1.25, 87.0 / 1.25), "");
    let crop = bare_frame_of(board.marks(), picture.frame()).unwrap();
    let origin = Origin { when: Some("Today"), program: Some("Browser") };
    let (width, height, pixels) =
        decoded(&marks::render_png(&picture, &[], crop, &origin, &marks::Inter));
    assert_eq!((width, height), (63, 87), "no column, no margin");
    for (y, line) in pixels.chunks_exact(width * 4).enumerate() {
        let from = ((51 + y) * 500 + 126) * 4;
        assert!(line == &picture.rgba()[from..from + width * 4], "row {y}");
    }
}
