//! A movement that is drawn step by step. There is one at a time for each ticker; a new one, or
//! [`Ticker::stop`], ends the one before at once.

use block2::RcBlock;
use objc2::rc::Retained;
use objc2_foundation::{NSRunLoop, NSRunLoopCommonModes, NSTimer};
use std::cell::RefCell;
use std::ptr::NonNull;
use std::rc::Rc;
use std::time::Instant;

const STEP: f64 = 1.0 / 120.0;

#[derive(Default)]
pub struct Ticker(RefCell<Option<Running>>);

struct Running {
    timer: Retained<NSTimer>,
    step: Rc<dyn Fn(f64)>,
    seconds: f64,
}

impl Ticker {
    /// Calls `step` with the seconds since now, at once and until `seconds` have gone; the last
    /// call always has exactly `seconds`.
    pub fn start(&self, seconds: f64, step: impl Fn(f64) + 'static) {
        self.stop();
        let step: Rc<dyn Fn(f64)> = Rc::new(step);
        step(0.0);
        let (began, inside) = (Instant::now(), step.clone());
        let block = RcBlock::new(move |timer: NonNull<NSTimer>| {
            let t = began.elapsed().as_secs_f64();
            if t >= seconds {
                // SAFETY: the timer that calls this is alive.
                unsafe { timer.as_ref() }.invalidate();
            }
            inside(t.min(seconds));
        });
        // SAFETY: the block and the timer stay on this thread, whose run loop it is.
        let timer = unsafe {
            let timer = NSTimer::timerWithTimeInterval_repeats_block(STEP, true, &block);
            // Also while a menu is open or the mouse is held.
            NSRunLoop::currentRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
            timer
        };
        self.0.replace(Some(Running { timer, step, seconds }));
    }

    /// Everything jumps to where it was going.
    pub fn stop(&self) {
        if let Some(running) = self.0.take()
            && running.timer.isValid()
        {
            running.timer.invalidate();
            (running.step)(running.seconds);
        }
    }
}
