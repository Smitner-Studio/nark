//! The picture of the screen, from the desktop portal: the one way that every desk has.

use crate::desk::{Desk, Part};
use crate::door::Knocks;
use ashpd::Error;
use ashpd::desktop::ResponseError;
use ashpd::desktop::screenshot::Screenshot;
use image::imageops::crop_imm;
use image::{ImageFormat, RgbaImage, load_from_memory_with_format};
use marks::Picture;
use std::fs::{File, remove_file};
use std::future::{Future, poll_fn};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::pin::{Pin, pin};
use std::task::Poll;
use url::Url;
use uuid::Uuid;

pub const NO_ANSWER: &str = "the desk had not yet answered whether there may be a picture of the screen; \
    press the key again to ask it anew";

/// What there is to mark.
pub enum Seen {
    /// There is no other screen, so it is this one.
    One(Picture),
    /// The desk puts the layer where the person works, and only then says which screen that is.
    Several(Shot),
}

/// A picture of the whole desk.
pub struct Shot {
    image: RgbaImage,
    scale: f32,
    parts: Vec<Part>,
}

impl Shot {
    /// The screen of this name.
    pub fn of(&self, name: Uuid) -> Option<Picture> {
        let Part { x, y, width, height, .. } =
            *self.parts.iter().find(|part| part.name == Some(name))?;
        let rgba = crop_imm(&self.image, x, y, width, height).to_image().into_raw();
        Picture::new(width, height, self.scale, rgba)
    }
}

/// The desk was asked for a picture. The first time it may ask the person whether that is allowed.
pub struct Asked(Pin<Box<dyn Future<Output = Result<PathBuf, Error>>>>);

impl Asked {
    pub fn now() -> Asked {
        Asked(Box::pin(ask()))
    }

    /// Where the picture lies. None if the key comes once more before that: a desk that never answers must
    /// not keep the key from working.
    pub fn answer(&mut self, knocks: &Knocks) -> Result<Option<PathBuf>, String> {
        let mut knocked = pin!(knocks.accept());
        gpui::block_on(poll_fn(|cx| match self.0.as_mut().poll(cx) {
            Poll::Ready(file) => Poll::Ready(file.map(Some).map_err(said)),
            Poll::Pending => knocked.as_mut().poll(cx).map(|_| Ok(None)),
        }))
    }

    /// Nobody wants it any more, but the desk may still lay it down, and there it must not stay.
    pub fn put_away(self) -> Result<(), String> {
        match gpui::block_on(self.0) {
            Ok(file) => read_away(&file).map(drop),
            Err(_) => Ok(()),
        }
    }
}

pub fn take(desk: &Desk, file: &Path) -> Result<Seen, String> {
    let bytes = read_away(file)?;
    let image = load_from_memory_with_format(&bytes, ImageFormat::Png);
    let image = image.map_err(|why| format!("the desk's picture cannot be read: {why}"))?;
    let image = image.into_rgba8();
    let (width, height) = image.dimensions();
    let (scale, parts) = desk.parts((width, height))?;
    if parts.len() > 1 {
        return Ok(Seen::Several(Shot { image, scale, parts }));
    }
    let picture = Picture::new(width, height, scale, image.into_raw());
    picture.map(Seen::One).ok_or("the desk's picture is empty".into())
}

async fn ask() -> Result<PathBuf, Error> {
    let shot = Screenshot::request().interactive(false).send().await?.response()?;
    let file = Url::parse(shot.uri().as_str()).ok().and_then(|uri| uri.to_file_path().ok());
    file.ok_or(Error::ParseError("it does not name a file"))
}

/// The portal hands over a file, and its place is up to the desk: that of wlroots writes
/// /tmp/out.png, that of KDE a new one among the person's pictures. It is a picture of their
/// screen, so its name goes before anything is done with it, and the rest is in memory alone.
fn read_away(file: &Path) -> Result<Vec<u8>, String> {
    let open = File::open(file);
    remove_file(file)
        .map_err(|why| format!("a picture of your screen is left at {}: {why}", file.display()))?;
    let mut bytes = Vec::new();
    let read = open.and_then(|mut open| open.read_to_end(&mut bytes));
    read.map_err(|why| format!("the desk's picture cannot be read: {why}"))?;
    Ok(bytes)
}

fn said(why: Error) -> String {
    match why {
        Error::Response(ResponseError::Cancelled) => {
            "nobody allowed a picture of the screen".into()
        }
        Error::Response(ResponseError::Other) => {
            "the desk gives no picture of the screen; its privacy settings may forbid it".into()
        }
        why => format!("the desk cannot be asked for a picture of the screen: {why}"),
    }
}
