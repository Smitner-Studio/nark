//! What the app does to the Mac around it, all in one place. The self-test and the film put a page
//! there instead, and so work the app itself and not something like it.

use crate::app::{App, More, later};
use crate::capture::{self, Done};
use crate::layer::Layer;
use crate::{clients, finish, guard, hotkey};
use flow::Input;
use std::time::Duration;

pub type Work = Box<dyn FnOnce() + Send>;

pub trait Outside {
    /// Take the picture of this layer's screen. `done` may run on any thread.
    fn take(&self, layer: &Layer, done: Done);

    /// Whether that picture leaves out what this app shows. If not, the layer must not draw anything
    /// before the picture is there.
    fn leaves_us_out(&self) -> bool;

    /// The layer comes up before everything else, and Esc is the app's.
    fn up(&self, layer: &Layer);

    fn down(&self, layer: Option<&Layer>);

    /// Fetch anew what macOS lists, so that the next picture need not wait for it.
    fn warm(&self, app: &App);

    /// Empty the clipboard, and put this picture on it if there is one. Whether that went well.
    fn clipboard(&self, picture: Option<&[u8]>) -> bool;

    /// Do this on a thread of its own: the main one has a picture to move.
    fn beside(&self, work: Work);

    /// A few words at the menu bar icon, for so long, and a button under them if there is more to do.
    fn say(&self, app: &App, words: &str, more: Option<More>, how_long: Duration);

    /// The small window comes to the front.
    fn show(&self, app: &App);

    /// Whether the layer is up or a letter is on its way. scripts/install.sh asks for it before it
    /// puts a new version in the place of this one.
    fn state(&self, busy: bool);
}

pub struct Mac;

impl Outside for Mac {
    fn take(&self, layer: &Layer, done: Done) {
        let (wide, high) = (layer.frame.width_px as usize, layer.frame.height_px as usize);
        capture::take(layer.display, wide, high, done);
    }

    fn leaves_us_out(&self) -> bool {
        capture::leaves_out_ourselves()
    }

    fn up(&self, layer: &Layer) {
        guard::up(|| later(|app| app.feed(Input::LostKeyboard)));
        hotkey::hold_escape(true);
        layer.raise();
    }

    fn down(&self, layer: Option<&Layer>) {
        guard::down();
        hotkey::hold_escape(false);
        if let Some(layer) = layer {
            layer.lower();
        }
    }

    fn warm(&self, app: &App) {
        app.warm();
    }

    fn clipboard(&self, picture: Option<&[u8]>) -> bool {
        match picture {
            Some(picture) => finish::copy(picture),
            None => {
                finish::clipboard();
                true
            }
        }
    }

    fn beside(&self, work: Work) {
        std::thread::spawn(work);
    }

    fn say(&self, app: &App, words: &str, more: Option<More>, how_long: Duration) {
        app.hang_out(words, more, how_long);
    }

    fn show(&self, app: &App) {
        app.bring_up();
    }

    fn state(&self, busy: bool) {
        if let Err(e) = clients::note_state(busy) {
            eprintln!("nark: whether it is busy is not kept: {e}");
        }
    }
}
