//! `mute`: a keyboard for a desk that has none, of which nobody knows the letters. A program that types for
//! a person brings such a one, and says only before its first key which letters it has. It is there until
//! this ends.

use std::error::Error;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};

struct Mute;

delegate_noop!(Mute: ignore WlSeat);
delegate_noop!(Mute: ZwpVirtualKeyboardManagerV1);
delegate_noop!(Mute: ZwpVirtualKeyboardV1);

impl Dispatch<WlRegistry, GlobalListContents> for Mute {
    fn event(
        _: &mut Mute,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Mute>,
    ) {
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let desk = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Mute>(&desk)?;
    let handle = queue.handle();
    let maker: ZwpVirtualKeyboardManagerV1 = globals.bind(&handle, 1..=1, ())?;
    let seat: WlSeat = globals.bind(&handle, 1..=1, ())?;
    let _keyboard = maker.create_virtual_keyboard(&seat, &handle, ());
    queue.roundtrip(&mut Mute)?;
    println!("ready");
    loop {
        queue.blocking_dispatch(&mut Mute)?;
    }
}
