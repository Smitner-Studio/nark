//! `pointer WIDE HIGH`: a mouse for a desk of this size, in points, that has none. It does what it
//! reads, a line at a time: `to X Y`, `down` and `up`, and goes when there is no more to read.

use std::error::Error;
use std::io::stdin;
use std::time::Instant;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_pointer::ButtonState;
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
    zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1,
};

/// BTN_LEFT, as the kernel numbers the buttons.
const LEFT: u32 = 0x110;

struct Mouse;

delegate_noop!(Mouse: ZwlrVirtualPointerManagerV1);
delegate_noop!(Mouse: ZwlrVirtualPointerV1);

impl Dispatch<WlRegistry, GlobalListContents> for Mouse {
    fn event(
        _: &mut Mouse,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Mouse>,
    ) {
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let size: Vec<u32> = std::env::args().skip(1).map(|n| n.parse()).collect::<Result<_, _>>()?;
    let [wide, high] = size[..] else { return Err("pointer WIDE HIGH".into()) };
    let desk = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Mouse>(&desk)?;
    let handle = queue.handle();
    let maker: ZwlrVirtualPointerManagerV1 = globals.bind(&handle, 1..=1, ())?;
    let mouse = maker.create_virtual_pointer(None, &handle, ());
    queue.roundtrip(&mut Mouse)?;
    let began = Instant::now();
    for line in stdin().lines() {
        let (line, now) = (line?, began.elapsed().as_millis() as u32);
        match line.split(' ').collect::<Vec<_>>()[..] {
            ["to", x, y] => mouse.motion_absolute(now, x.parse()?, y.parse()?, wide, high),
            ["down"] => mouse.button(now, LEFT, ButtonState::Pressed),
            ["up"] => mouse.button(now, LEFT, ButtonState::Released),
            _ => return Err(format!("a mouse does not know: {line}").into()),
        }
        mouse.frame();
        queue.roundtrip(&mut Mouse)?;
    }
    Ok(())
}
