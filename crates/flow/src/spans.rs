//! How long a step took, said the same way on every system, for `scripts/spans.sh` to read.

use std::time::Duration;

pub fn span(step: &str, took: Duration) -> String {
    format!("span {step} {:.1} ms", took.as_secs_f64() * 1000.0)
}
