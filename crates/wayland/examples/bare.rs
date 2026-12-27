//! `bare SOCKET`: a second door to this desk, at SOCKET. Sway shows a program that comes through it
//! only what every desk has: no layers, and a clipboard for nobody but who has the keyboard. It is
//! there until this ends.

use std::error::Error;
use std::os::fd::AsFd;
use std::os::unix::net::UnixListener;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols::wp::security_context::v1::client::{
    wp_security_context_manager_v1::WpSecurityContextManagerV1,
    wp_security_context_v1::WpSecurityContextV1,
};

struct Door;

delegate_noop!(Door: WpSecurityContextManagerV1);
delegate_noop!(Door: WpSecurityContextV1);

impl Dispatch<WlRegistry, GlobalListContents> for Door {
    fn event(
        _: &mut Door,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Door>,
    ) {
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let socket = std::env::args().nth(1).ok_or("bare SOCKET")?;
    let desk = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Door>(&desk)?;
    let handle = queue.handle();
    let maker: WpSecurityContextManagerV1 = globals.bind(&handle, 1..=1, ())?;
    let door = UnixListener::bind(&socket)?;
    // The desk closes the door when `_ours` is gone.
    let (theirs, _ours) = std::io::pipe()?;
    let context = maker.create_listener(door.as_fd(), theirs.as_fd(), &handle, ());
    context.set_sandbox_engine("nark.test".into());
    context.set_app_id("nark".into());
    context.set_instance_id("bare".into());
    context.commit();
    queue.roundtrip(&mut Door)?;
    println!("ready");
    loop {
        std::thread::park();
    }
}
