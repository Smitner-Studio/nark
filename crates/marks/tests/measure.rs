use marks::{
    ACCENT, Board, Frame, INK, Mark, Part, Picture, Point, Rect, Shape, TOLERANCE, point, shapes,
};

fn render(picture: &Picture, marks: &[Mark]) -> Picture {
    marks::render(picture, &shapes(marks, picture.frame()), picture.frame().bounds())
}

fn render_png(picture: &Picture, marks: &[Mark]) -> Vec<u8> {
    render(picture, marks).png()
}

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn place(&mut self, frame: &Frame) -> Point {
        let mut up_to = |limit: f32| (self.next() % 10_000) as f32 / 10_000.0 * limit;
        point(up_to(frame.width()), up_to(frame.height()))
    }
}

fn frame(width: f32, height: f32, scale: f32) -> Frame {
    Frame { width_px: (width * scale) as u32, height_px: (height * scale) as u32, scale }
}

fn filled(frame: Frame, mut pixel: impl FnMut() -> [u8; 4]) -> Picture {
    let count = frame.width_px * frame.height_px;
    let rgba = (0..count).flat_map(|_| pixel()).collect();
    Picture::new(frame.width_px, frame.height_px, frame.scale, rgba).unwrap()
}

fn arrow(board: &mut Board, tail: Point, head: Point) {
    board.begin_arrow(tail);
    board.drag(head);
    board.end();
}

fn hide(board: &mut Board, from: Point, to: Point) {
    board.begin_hide(from);
    board.drag(to);
    assert!(board.end());
}

fn color_at(picture: &Picture, p: Point) -> Option<u32> {
    let frame = picture.frame();
    let (x, y) = ((p.x * frame.scale).floor(), (p.y * frame.scale).floor());
    let inside = x >= 0.0 && y >= 0.0 && x < frame.width_px as f32 && y < frame.height_px as f32;
    inside.then(|| {
        let at = (y as usize * frame.width_px as usize + x as usize) * 4;
        let p = &picture.rgba()[at..at + 4];
        u32::from_be_bytes([0, p[0], p[1], p[2]])
    })
}

#[test]
fn a_mark_is_picked_within_12_points_and_not_from_20_on_both_scales() {
    for scale in [1.0, 2.0] {
        let frame = frame(1312.0, 688.0, scale);
        let pick = |board: &Board, p: Point| {
            board.pick(frame.from_px(p.x * scale, p.y * scale), TOLERANCE)
        };
        let mut board = Board::new(frame);
        let (tail, head) = (point(300.0, 200.0), point(700.0, 500.0));
        arrow(&mut board, tail, head);
        let drawn = render(&filled(frame, || [9, 9, 9, 255]), board.marks());
        let (along, across) = (point(0.8, 0.6), point(-0.6, 0.8));
        for step in 1..=10 {
            let on = tail + (head - tail) * (step as f32 / 10.0);
            for side in [-1.0, 1.0] {
                let near = pick(&board, on + across * (11.9 * side));
                assert_eq!(near.map(|pick| pick.index), Some(0), "scale {scale}, step {step}");
                assert_eq!(pick(&board, on + across * (20.0 * side)), None);
            }
            if step < 10 {
                assert_eq!(color_at(&drawn, on), Some(ACCENT));
            }
        }
        assert_eq!(pick(&board, head + along * 20.0), None);
        let part = |p| pick(&board, p).unwrap().part;
        assert_eq!(part(tail), Part::Tail);
        assert_eq!(part((tail + head) * 0.5), Part::Whole);
        assert_eq!(part(head), Part::Head);

        let mut board = Board::new(frame);
        board.click_number(point(500.0, 300.0));
        assert!(pick(&board, point(524.0 + 11.9, 300.0)).is_some());
        assert!(pick(&board, point(524.0 + 20.0, 300.0)).is_none());

        let mut board = Board::new(frame);
        hide(&mut board, point(100.0, 100.0), point(200.0, 150.0));
        assert!(pick(&board, point(150.0, 125.0)).is_some());
        assert!(pick(&board, point(211.9, 125.0)).is_some());
        assert!(pick(&board, point(220.0, 125.0)).is_none());
    }
}

#[test]
fn one_end_moves_alone_and_a_whole_mark_stays_on_the_picture() {
    let mut board = Board::new(frame(1000.0, 600.0, 2.0));
    let (tail, head) = (point(300.0, 200.0), point(700.0, 500.0));
    arrow(&mut board, tail, head);
    let mut drag = |from: Point, to: Point| {
        let pick = board.pick(from, TOLERANCE).unwrap();
        board.begin_move(pick, from);
        board.drag(to);
        assert!(board.end());
        board.marks()[0].clone()
    };
    let mark = drag(head, point(800.0, 100.0));
    assert_eq!(mark, Mark::Arrow { tail, head: point(800.0, 100.0), number: 1 });
    let mark = drag(tail, point(200.0, 400.0));
    let (tail, head) = (point(200.0, 400.0), point(800.0, 100.0));
    assert_eq!(mark, Mark::Arrow { tail, head, number: 1 });
    let mark = drag(point(500.0, 250.0), point(1000.0, 250.0));
    let by = point(200.0, 0.0);
    assert_eq!(mark, Mark::Arrow { tail: tail + by, head: head + by, number: 1 });
}

#[test]
fn a_thousand_random_steps_undo_to_nothing_and_redo_to_the_same_bytes() {
    for seed in [7, 1042, 99_991] {
        let mut dice = Dice(seed);
        let frame = frame(300.0, 200.0, 1.0);
        let picture = filled(frame, || [200, 210, 220, 255]);
        let mut board = Board::new(frame);
        for _ in 0..1000 {
            let (from, to) = (dice.place(&frame), dice.place(&frame));
            let under = board.pick(from, TOLERANCE);
            let (step, before) = (dice.next() % 13, board.marks().to_vec());
            match (step, under) {
                (0..=2, _) => arrow(&mut board, from, to),
                (3, _) => board.click_number(from),
                (4, _) => {
                    board.begin_hide(from);
                    board.drag(to);
                    board.end();
                }
                (5 | 6, Some(pick)) => {
                    board.begin_move(pick, from);
                    board.drag(dice.place(&frame));
                    board.drag(to);
                    board.end();
                }
                (7, Some(pick)) => assert!(board.delete(pick.index)),
                (10, _) => {
                    board.begin_region(from);
                    board.drag(to);
                    board.end();
                }
                (11 | 12, Some(pick)) => _ = board.set_text(pick.index, format!("{to:?}")),
                (8, _) => _ = board.undo(),
                (9, _) => _ = board.redo(),
                _ => {}
            }
            if !matches!(step, 8 | 9) && board.marks() != before {
                let after = board.marks().to_vec();
                assert!(board.undo() && board.marks() == before, "step {step} is not undone");
                assert!(board.redo() && board.marks() == after);
            }
            let numbers: Vec<u32> = board.marks().iter().filter_map(number_of).collect();
            assert!(numbers.iter().copied().eq(1..=numbers.len() as u32), "{numbers:?}");
        }
        while board.redo() {}
        let (marks, png) = (board.marks().to_vec(), render_png(&picture, board.marks()));
        let mut steps = 0;
        while board.undo() {
            steps += 1;
        }
        assert!(steps > 400, "only {steps} steps were kept");
        assert!(board.marks().is_empty());
        assert!(render_png(&picture, board.marks()) == picture.png());
        while board.redo() {
            steps -= 1;
        }
        assert_eq!(steps, 0);
        assert_eq!(board.marks(), marks);
        assert!(render_png(&picture, board.marks()) == png);
    }
}

fn number_of(mark: &Mark) -> Option<u32> {
    match mark {
        Mark::Hide { .. } => None,
        Mark::Region { number, .. } | Mark::Arrow { number, .. } | Mark::Number { number, .. } => {
            Some(*number)
        }
    }
}

#[test]
fn no_pixel_under_a_hidden_block_survives() {
    for scale in [1.0, 1.5, 2.0] {
        for start in [40.0, 40.25, 40.5, 40.75, 41.0 / 3.0] {
            check_hidden(frame(200.0, 120.0, scale), start);
        }
    }
}

fn check_hidden(frame: Frame, start: f32) {
    let rect = Rect { x: start, y: start / 2.0, width: 60.5, height: 30.25 };
    let mut board = Board::new(frame);
    let corner = point(rect.x, rect.y);
    hide(&mut board, corner, corner + point(rect.width, rect.height));

    let size = 1.0 / frame.scale;
    let meets =
        |at: f32, start: f32, length: f32| at + size > start + 1e-3 && at < start + length - 1e-3;
    let touched = |i: usize| {
        let (x, y) = (i as u32 % frame.width_px, i as u32 / frame.width_px);
        meets(x as f32 * size, rect.x, rect.width) && meets(y as f32 * size, rect.y, rect.height)
    };
    let mut dice = Dice(5);
    let noise = filled(frame, || {
        let [r, g, b, ..] = dice.next().to_le_bytes();
        [r | 128, g, b, 255]
    });
    let mut other = noise.rgba().to_vec();
    for (_, pixel) in
        other.as_chunks_mut::<4>().0.iter_mut().enumerate().filter(|(i, _)| touched(*i))
    {
        *pixel = [!pixel[0], !pixel[1], !pixel[2], 77];
    }
    let other = Picture::new(frame.width_px, frame.height_px, frame.scale, other).unwrap();

    let hidden = render(&noise, board.marks());
    let [_, r, g, b] = INK.to_be_bytes();
    let pairs = noise.rgba().as_chunks::<4>().0.iter().zip(hidden.rgba().as_chunks::<4>().0);
    for (i, (before, after)) in pairs.enumerate() {
        let want = if touched(i) { &[r, g, b, 255] } else { before };
        assert_eq!(after, want, "pixel {i}, scale {}, start {start}", frame.scale);
    }
    arrow(&mut board, point(10.0, 100.0), corner + point(20.0, 5.0));
    assert!(render_png(&noise, board.marks()) == render_png(&other, board.marks()));
}

#[test]
fn an_arrow_stays_an_arrow_at_every_length_angle_and_edge() {
    let mut seen = 0;
    let starts = [(0.0, 0.0), (500.0, 0.0), (250.0, 200.0), (3.0, 200.0), (250.0, 400.0)];
    for scale in [1.0, 2.0] {
        let frame = frame(500.0, 400.0, scale);
        let paper = filled(frame, || [0x20, 0x30, 0x40, 255]);
        for length in [8.1, 12.0, 20.0, 35.0, 60.0, 100.0, 200.0, 400.0, 640.0] {
            for sixteenth in 0..16 {
                let turn = sixteenth as f32 * std::f32::consts::TAU / 16.0;
                let way = point(turn.cos(), turn.sin()) * length;
                for (x, y) in starts {
                    let mut board = Board::new(frame);
                    arrow(&mut board, point(x, y), point(x, y) + way);
                    if let Some(&Mark::Arrow { head, .. }) = board.marks().first() {
                        let what = format!("scale {scale}, {length} long, {turn}, from {x},{y}");
                        check_arrow(&render(&paper, board.marks()), &board, head, &what);
                        seen += 1;
                    }
                }
            }
        }
    }
    assert!(seen > 700, "only {seen} arrows were drawn");
}

fn check_arrow(drawn: &Picture, board: &Board, tip: Point, what: &str) {
    const PAPER: u32 = 0x203040;
    let list = shapes(board.marks(), board.frame());
    let [_, Shape::Fill { outline, .. }, _, _, Shape::Text { centre, .. }] = &list[..] else {
        panic!("{what}: {list:?}");
    };
    let frame = board.frame();
    assert!(centre.x > 26.9 && centre.x < frame.width() - 26.9, "{what}: disc cut off");
    assert!(centre.y > 26.9 && centre.y < frame.height() - 26.9, "{what}: disc cut off");
    let length = centre.distance(tip);
    let visible = length - 27.0;
    assert!(visible > 30.0, "{what}: only {visible} to see");

    let along = (tip - *centre) * (1.0 / length);
    let across = point(-along.y, along.x);
    let split = |p: &Point| {
        let p = *p - tip;
        (p.x * along.x + p.y * along.y, p.x * across.x + p.y * across.y)
    };
    let corners: Vec<_> = outline.iter().map(split).collect();
    let reach = corners.iter().map(|p| p.0).fold(f32::MIN, f32::max);
    assert!((-2.0..=0.01).contains(&reach), "{what}: the tip is {reach} from its place");
    let (back, wing) = corners.iter().fold((0.0, 0.0), |a, p| if p.1 > a.1 { *p } else { a });
    let end = corners.iter().filter(|p| p.0 < 25.0 - length);
    let shaft = end.map(|p| p.1).fold(0.0, f32::max);
    assert!(shaft > 1.0 && wing > 3.0 * shaft, "{what}: wing {wing}, shaft {shaft}");
    assert!(-back < 0.65 * visible, "{what}: all head, no shaft");

    let is = |u: f32, v: f32, want: u32| {
        let got = color_at(drawn, tip + along * u + across * v);
        assert!(got.is_none_or(|got| got == want), "{what}: at {u},{v} is {got:06x?}");
        got.is_some()
    };
    assert!(is(back * 0.5, 0.0, ACCENT), "{what}: no head on the picture");
    assert!(is((back - visible) / 2.0, 0.0, ACCENT), "{what}: no shaft on the picture");
    let wings = [is(back * 0.9, wing * 0.6, ACCENT), is(back * 0.9, -wing * 0.6, ACCENT)];
    assert!(wings.contains(&true), "{what}: no wing on the picture");
    is(back * 0.9, wing + 8.0, PAPER);
    is(back * 0.9, -wing - 8.0, PAPER);
    is(9.0, 0.0, PAPER);
}
