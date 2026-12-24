//! motion.json is the reference: what must come out for each 1/120 second.

use flow::motion::{self, CLOSE_TIME, FLY_TIME, ease, flight, swing};
use serde_json::Value;

#[test]
fn a_comment_has_weight_and_its_number_rings_out() {
    let steps =
        |from: f64, to: f64| (0..=60).map(move |i| from + (to - from) * f64::from(i) / 60.0);
    assert_eq!((flight(0.0).way, flight(0.0).small, flight(0.0).long), (0.0, 0.0, 0.0));
    let last = flight(FLY_TIME);
    assert!((last.way - 1.0).abs() < 1e-9 && last.small == 1.0 && last.long == 0.0, "{last:?}");
    let least = steps(0.0, FLY_TIME).map(|t| flight(t).way).fold(0.0, f64::min);
    assert!((-0.1..-0.02).contains(&least), "it leans back first: {least}");
    assert_eq!((swing(FLY_TIME), swing(CLOSE_TIME)), (0.0, 0.0));
    assert!(swing(FLY_TIME + 0.04) > 0.6, "the blow");
    assert!(steps(FLY_TIME, CLOSE_TIME).any(|t| swing(t) < -0.1), "and back beyond its place");
    assert!(swing(CLOSE_TIME - 0.001).abs() < 0.02, "it ends at rest, not with a jump");
}

#[test]
fn as_it_was_drawn_and_approved() {
    let all: Value = serde_json::from_str(include_str!("motion.json")).unwrap();
    let names: Vec<_> =
        all["columns"].as_array().unwrap().iter().map(|name| name.as_str().unwrap()).collect();
    let rows = all["out"].as_array().unwrap();
    assert!(rows.len() > 10);
    for (i, row) in rows.iter().enumerate() {
        let t = i as f64 / 120.0;
        let wanted = |name: &str| {
            let at = names.iter().position(|n| *n == name).unwrap();
            row[at].as_f64().unwrap()
        };
        let ours = [
            // The look has made it darker since; how it comes is the same.
            ("dim", 0.38 * ease(t, motion::DIM_TIME)),
            ("land", motion::LAND * (1.0 - motion::LAND_SPRING.at(t))),
            ("number", motion::number(t)),
        ];
        for (name, value) in ours {
            assert!((value - wanted(name)).abs() < 0.01, "{name} at {t}: {value}");
        }
    }
}
