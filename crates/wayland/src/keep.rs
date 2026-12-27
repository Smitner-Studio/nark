//! A file of each picture, for whoever asks for it with `--keep FOLDER`. Without that a picture that was
//! only copied is written nowhere.

use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

pub struct Keep(PathBuf);

impl Keep {
    /// Asked before the person has written anything.
    pub fn into(folder: &str) -> Result<Keep, String> {
        let folder = PathBuf::from(folder);
        if folder.is_dir() {
            Ok(Keep(folder))
        } else {
            Err(format!("there is no folder {}", folder.display()))
        }
    }

    /// By its moment, so by their names they lie in the order in which they were made.
    pub fn put(&self, png: &[u8]) -> Result<(), String> {
        let name = jiff::Zoned::now().strftime("%Y%m%d-%H%M%S%.3f-nark.png").to_string();
        let file = self.0.join(name);
        let private = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&file);
        private
            .and_then(|mut out| out.write_all(png))
            .map_err(|why| format!("the picture could not be kept as {}: {why}", file.display()))
    }
}
