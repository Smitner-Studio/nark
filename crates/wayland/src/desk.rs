//! What there is to know about the desk before anything is shown or taken.

use uuid::Uuid;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_keyboard::{self, KeymapFormat, WlKeyboard};
use wayland_client::protocol::wl_output::{self, WlOutput};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::{self, Capability, WlSeat};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::xdg::xdg_output::zv1::client::{
    zxdg_output_manager_v1::ZxdgOutputManagerV1,
    zxdg_output_v1::{self, ZxdgOutputV1},
};

/// One screen, in points of the desk, on which they lie beside each other.
struct Screen {
    /// As GPUI calls the screen that a window is on. None where the desk gives it no name.
    name: Option<Uuid>,
    place: (i32, i32),
    size: (i32, i32),
}

/// Which part of a picture of the whole desk a screen is, in pixels.
#[derive(Clone, Copy)]
pub struct Part {
    pub name: Option<Uuid>,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

pub struct Desk {
    /// Whether it lets a program lie over everything else. Not every desk does.
    pub layers: bool,
    /// Whether a program without the keyboard may copy. Elsewhere `wl-copy` takes it from us for a moment.
    pub copies: bool,
    /// None unless the desk says of each how large it is.
    screens: Option<Vec<Screen>>,
}

/// What the desk has said until now.
struct Said {
    screens: Vec<Screen>,
    /// Whether it has said which letters are on its keyboard. None where it has no keyboard.
    letters: Option<bool>,
}

impl Desk {
    pub fn look() -> Result<Desk, String> {
        let desk = Connection::connect_to_env().map_err(|why| format!("no Wayland desk: {why}"))?;
        let no_answer = "the Wayland desk does not answer";
        let (globals, mut queue) = registry_queue_init::<Said>(&desk).map_err(|_| no_answer)?;
        let (all, handle) = (globals.contents().clone_list(), queue.handle());
        let outputs: Vec<_> = all.iter().filter(|one| one.interface == "wl_output").collect();
        let nothing = |_: &_| Screen { name: None, place: (0, 0), size: (0, 0) };
        let screens = outputs.iter().map(nothing).collect();
        let mut said = Said { screens, letters: None };
        if let Ok(measure) = globals.bind::<ZxdgOutputManagerV1, _, _>(&handle, 1..=3, ()) {
            for (which, output) in outputs.iter().enumerate() {
                // From version 4 on it says its name.
                let version = output.version.min(4);
                let screen: WlOutput =
                    globals.registry().bind(output.name, version, &handle, which);
                measure.get_xdg_output(&screen, &handle, which);
            }
            queue.roundtrip(&mut said).map_err(|_| no_answer)?;
        }
        // GPUI breaks off in the middle of it when such a keyboard comes to its window. It happens on a
        // desk where nobody has typed yet and the only keyboard is a program's.
        for seat in all.iter().filter(|one| one.interface == "wl_seat") {
            globals.registry().bind::<WlSeat, _, _>(seat.name, 1, &handle, ());
        }
        // First it says that there is a keyboard, and once that is asked for, its letters.
        for _ in 0..2 {
            queue.roundtrip(&mut said).map_err(|_| no_answer)?;
        }
        if said.letters == Some(false) {
            return Err("the desk does not know the letters of its keyboard yet; press any key, and then try again".into());
        }
        let has = |name: &str| all.iter().any(|one| one.interface == name);
        let layers = has("zwlr_layer_shell_v1");
        let copies = has("ext_data_control_manager_v1") || has("zwlr_data_control_manager_v1");
        let is_known = |screen: &Screen| screen.size.0 > 0 && screen.size.1 > 0;
        let is_told = !said.screens.is_empty() && said.screens.iter().all(is_known);
        Ok(Desk { layers, copies, screens: is_told.then_some(said.screens) })
    }

    /// Asked before a picture is taken: without this nobody could tell what is where on it.
    pub fn is_measured(&self) -> Result<(), String> {
        self.screens().map(drop)
    }

    fn screens(&self) -> Result<&[Screen], String> {
        self.screens.as_deref().ok_or("the desk does not say how large its screens are".into())
    }

    /// How many pixels of a picture of this size make a point, and which part of it each screen is. The
    /// picture holds the whole desk, as sharp as its sharpest screen.
    pub fn parts(&self, (width, height): (u32, u32)) -> Result<(f32, Vec<Part>), String> {
        let screens = self.screens()?;
        let least = |of: fn(&Screen) -> i32| screens.iter().map(of).min().unwrap_or_default();
        let most = |of: fn(&Screen) -> i32| screens.iter().map(of).max().unwrap_or_default();
        let (left, top) = (least(|s| s.place.0), least(|s| s.place.1));
        let wide = (most(|s| s.place.0 + s.size.0) - left) as f32;
        let high = (most(|s| s.place.1 + s.size.1) - top) as f32;
        let scale = width as f32 / wide;
        // The desk rounds its sizes to whole points, and the picture may be rounded, too.
        if (height as f32 / scale - high).abs() > 2.0 {
            return Err(format!(
                "the picture of {width} by {height} is not one of this desk of {wide} by {high}"
            ));
        }
        let px = |points: i32, end: u32| ((points as f32 * scale).round() as u32).min(end);
        let part = |screen: &Screen| {
            let (from_left, from_top) = (screen.place.0 - left, screen.place.1 - top);
            let (x, y) = (px(from_left, width), px(from_top, height));
            let right = px(from_left + screen.size.0, width);
            let bottom = px(from_top + screen.size.1, height);
            Part { name: screen.name, x, y, width: right - x, height: bottom - y }
        };
        Ok((scale, screens.iter().map(part).collect()))
    }
}

delegate_noop!(Said: ZxdgOutputManagerV1);

impl Dispatch<WlRegistry, GlobalListContents> for Said {
    fn event(
        _: &mut Said,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Said>,
    ) {
    }
}

impl Dispatch<WlOutput, usize> for Said {
    fn event(
        said: &mut Said,
        _: &WlOutput,
        event: wl_output::Event,
        which: &usize,
        _: &Connection,
        _: &QueueHandle<Said>,
    ) {
        if let wl_output::Event::Name { name } = event {
            // GPUI makes the same of it.
            let name = Uuid::new_v5(&Uuid::NAMESPACE_DNS, name.as_bytes());
            said.screens[*which].name = Some(name);
        }
    }
}

impl Dispatch<WlSeat, ()> for Said {
    fn event(
        said: &mut Said,
        seat: &WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        handle: &QueueHandle<Said>,
    ) {
        if let wl_seat::Event::Capabilities { capabilities: WEnum::Value(has) } = event
            && has.contains(Capability::Keyboard)
        {
            said.letters.get_or_insert(false);
            seat.get_keyboard(handle, ());
        }
    }
}

impl Dispatch<WlKeyboard, ()> for Said {
    fn event(
        said: &mut Said,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Said>,
    ) {
        if let wl_keyboard::Event::Keymap { format, .. } = event {
            said.letters = Some(format == WEnum::Value(KeymapFormat::XkbV1));
        }
    }
}

impl Dispatch<ZxdgOutputV1, usize> for Said {
    fn event(
        said: &mut Said,
        _: &ZxdgOutputV1,
        event: zxdg_output_v1::Event,
        which: &usize,
        _: &Connection,
        _: &QueueHandle<Said>,
    ) {
        let screen = &mut said.screens[*which];
        match event {
            zxdg_output_v1::Event::LogicalPosition { x, y } => screen.place = (x, y),
            zxdg_output_v1::Event::LogicalSize { width, height } => screen.size = (width, height),
            _ => {}
        }
    }
}
