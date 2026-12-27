//! The key once more while the layer is up, and it goes, as on the Mac. Here each press starts a program
//! of its own: the second one knocks at the door of the first, and ends.

use async_io::Async;
use std::env::var_os;
use std::fs::remove_file;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};

/// Held as long as the layer is up. After that the key takes a new picture.
pub struct Door(PathBuf);

/// Where a knock is heard.
pub type Knocks = Async<UnixListener>;

/// None if a layer is up already. It goes now.
pub fn open() -> Result<Option<(Door, Knocks)>, String> {
    let folder = var_os("XDG_RUNTIME_DIR").ok_or("the desk names no XDG_RUNTIME_DIR")?;
    let place = Path::new(&folder).join("nark");
    if UnixStream::connect(&place).is_ok() {
        return Ok(None);
    }
    // One that was ended from outside leaves it behind.
    let _ = remove_file(&place);
    let knocks = UnixListener::bind(&place).and_then(Async::new);
    let knocks = knocks.map_err(|why| format!("{}: {why}", place.display()))?;
    Ok(Some((Door(place), knocks)))
}

impl Drop for Door {
    fn drop(&mut self) {
        let _ = remove_file(&self.0);
    }
}
