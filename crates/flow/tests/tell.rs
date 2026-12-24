//! tell.json is the reference: what must come out for each 1/60 second.

use flow::tell::{self, telling};
use serde_json::Value;

#[test]
fn as_it_was_drawn_and_approved() {
    let all: Value = serde_json::from_str(include_str!("tell.json")).unwrap();
    for (i, row) in all["out"].as_array().unwrap().iter().enumerate() {
        let v = |i: usize| row[i].as_f64();
        // The file has the times rounded; it begins two steps before Enter.
        let t = (i as f64 - 2.0) / 60.0;
        let pose = telling(t);
        let ours = [Some(pose.hat), Some(pose.tilt), Some(pose.squash), Some(pose.eyes)];
        assert_eq!(pose.note.is_some(), v(1).is_some(), "the note at {t}");
        let pairs = ours.into_iter().enumerate().map(|(i, value)| (value, v(i + 2)));
        for (ours, theirs) in pairs.chain([(pose.note, v(1))]) {
            let (Some(ours), Some(theirs)) = (ours, theirs) else { continue };
            assert!((ours - theirs).abs() < 0.0001, "at {t}: {ours}, not {theirs}");
        }
    }
    let still = telling(tell::END);
    assert!(still.hat.abs() + still.eyes.abs() + still.squash.abs() < 0.001, "{still:?}");
}

#[test]
fn a_refused_note_comes_all_the_way_out() {
    use flow::tell::{OUT, refused};
    assert_eq!(refused(0.0).note, Some(1.0));
    assert!(refused(OUT * 0.99).note.unwrap() < 0.01);
    assert!(refused(OUT * 0.9).hat > 3.0, "the hat is up while the note comes out");
    assert_eq!(refused(OUT + 0.05).hat, 0.0);
}
