use crate::column::{Column, column};
use crate::look::INK;
use crate::look::sent::{BESIDE, LARGEST};
use crate::region::rounded;
use crate::text::lines_in;
use crate::{Canvas, Frame, Letters, Mark, Origin, Point, Rect, Shape, shapes, text_outlines};
use std::{slice, thread};
use tiny_skia::{
    ColorU8, FillRule, Paint, PathBuilder, PixmapMut, PremultipliedColorU8, Transform,
};

/// Fixed, so that the bytes do not depend on how many cores a machine has.
const BANDS: usize = 8;

/// The pixels of a screenshot: RGBA, 8 bits each, alpha not multiplied in, rows from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    frame: Frame,
    rgba: Vec<u8>,
}

impl Picture {
    /// None if the size is empty, the scale is not above zero, or `rgba` has another length.
    pub fn new(width_px: u32, height_px: u32, scale: f32, rgba: Vec<u8>) -> Option<Picture> {
        let bytes = u64::from(width_px) * u64::from(height_px) * 4;
        let fits = bytes > 0 && bytes == rgba.len() as u64 && scale > 0.0 && scale.is_finite();
        let frame = Frame { width_px, height_px, scale };
        fits.then_some(Picture { frame, rgba })
    }

    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    pub fn png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.frame.width_px, self.frame.height_px);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().expect("the size was checked in new");
        writer.write_image_data(&self.rgba).expect("the length was checked in new");
        writer.finish().expect("writing to a Vec does not fail");
        out
    }
}

/// The marked picture as it goes out, and beside it the comments, if there are any, as `letters`
/// writes them.
pub fn render_png(
    picture: &Picture,
    marks: &[Mark],
    crop: Rect,
    origin: &Origin,
    letters: &dyn Letters,
) -> Vec<u8> {
    let picture = render(picture, &shapes(marks, &picture.frame), crop);
    let Some(column) = column(marks, origin, letters) else { return picture.png() };
    let zoom = (picture.frame.width() / BESIDE).clamp(1.0, LARGEST);
    // Many words are set smaller rather than far below the end of the picture.
    let zooms =
        std::iter::successors(Some(zoom), |zoom| (*zoom > 1.0).then(|| (zoom - 0.2).max(1.0)));
    let scale = picture.frame.scale;
    let fits = |frame: &Frame| frame.height_px <= picture.frame.height_px;
    let frame = zooms.map(|zoom| column.frame(scale * zoom)).find(fits);
    beside(&picture, &column, frame.unwrap_or(column.frame(scale))).png()
}

/// The part of the picture in `crop`, at full size, with `list` from [`shapes`] painted on it.
/// `crop` comes from [`frame_of`](crate::frame_of), or is [`Frame::bounds`] for all of it.
pub fn render(picture: &Picture, list: &[Shape], crop: Rect) -> Picture {
    let whole = picture.frame;
    let [left, top, right, bottom] = whole.cut(crop);
    let wide = whole.width_px as usize * 4;
    let mut rgba = Vec::with_capacity((right - left) * (bottom - top) * 4);
    for line in picture.rgba.chunks_exact(wide).take(bottom).skip(top) {
        rgba.extend_from_slice(&line[left * 4..right * 4]);
    }
    let solid = rgba.chunks_exact(4).all(|p| p[3] == 255);
    if !solid {
        for p in rgba.chunks_exact_mut(4) {
            let c = ColorU8::from_rgba(p[0], p[1], p[2], p[3]).premultiply();
            p.copy_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
        }
    }
    let (width_px, height_px) = ((right - left) as u32, (bottom - top) as u32);
    let frame = Frame { width_px, height_px, scale: whole.scale };
    paint(&mut rgba, frame, [left, top], list);
    if !solid {
        for p in rgba.chunks_exact_mut(4) {
            let c = PremultipliedColorU8::from_rgba(p[0], p[1], p[2], p[3])
                .expect("a pixmap is premultiplied")
                .demultiply();
            p.copy_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
        }
    }
    Picture { frame, rgba }
}

/// The picture on the left, untouched and at the top; the ground goes on below the shorter one.
fn beside(picture: &Picture, column: &Column, frame: Frame) -> Picture {
    let [_, r, g, b] = INK.to_be_bytes();
    let ground = |pixels: u32| [r, g, b, 255].repeat(pixels as usize);
    let left = picture.frame;
    let height_px = left.height_px.max(frame.height_px);
    let frame = Frame { height_px, ..frame };
    let mut right = ground(frame.width_px * height_px);
    paint(&mut right, frame, [0, 0], &column.shapes);
    let mut canvas = Canvas { frame, rgba: &mut right };
    column.words.iter().for_each(|words| words.draw(&mut canvas));

    let below = ground(left.width_px);
    let lines = picture.rgba.chunks_exact(below.len()).chain(std::iter::repeat(&below[..]));
    let mut rgba = Vec::with_capacity(right.len() + below.len() * height_px as usize);
    for (line, beside_it) in lines.zip(right.chunks_exact(frame.width_px as usize * 4)) {
        rgba.extend_from_slice(line);
        rgba.extend_from_slice(beside_it);
    }
    let width_px = left.width_px + frame.width_px;
    Picture { frame: Frame { width_px, height_px, scale: left.scale }, rgba }
}

fn paint(rgba: &mut [u8], frame: Frame, origin: [usize; 2], list: &[Shape]) {
    bands(rgba, frame, origin, |band| band.paint(list));
}

/// Paints into `rgba`, whose first pixel is the one at `left` and `top` for `paint`.
pub(crate) fn bands(
    rgba: &mut [u8],
    frame: Frame,
    [left, top]: [usize; 2],
    paint: impl Fn(&mut Band) + Sync,
) {
    let row = frame.width_px as usize * 4;
    let rows = (frame.height_px as usize).div_ceil(BANDS);
    thread::scope(|scope| {
        for (i, band) in rgba.chunks_mut(rows * row).enumerate() {
            let mut band = Band { rgba: band, left, top: top + i * rows, frame };
            let paint = &paint;
            scope.spawn(move || paint(&mut band));
        }
    });
}

/// Some rows of the picture, painted beside the others.
pub(crate) struct Band<'a> {
    rgba: &'a mut [u8],
    left: usize,
    top: usize,
    frame: Frame,
}

impl Band<'_> {
    fn paint(&mut self, list: &[Shape]) {
        for shape in list {
            match shape {
                Shape::Fill { outline, color } => self.fill(slice::from_ref(outline), *color),
                Shape::Text { centre, size, text, color } => {
                    self.fill(&text_outlines(*centre, *size, text), *color);
                }
                Shape::Lines { at, size, line_height, lines, weight, color, .. } => {
                    self.fill(&lines_in(*weight, *at, *size, *line_height, lines), *color);
                }
                Shape::Frame { rect, radius, width, color } => {
                    let half = width / 2.0;
                    let outer = rounded(&rect.grown(half), [radius + half; 4]);
                    let mut inner = rounded(&rect.grown(-half), [radius - half; 4]);
                    inner.reverse();
                    self.fill(&[outer, inner], *color);
                }
                Shape::Block { rect, color } => self.block(rect, *color),
            }
        }
    }

    pub(crate) fn fill(&mut self, contours: &[Vec<Point>], color: u32) {
        let mut path = PathBuilder::new();
        for contour in contours {
            for (i, p) in contour.iter().enumerate() {
                if i == 0 { path.move_to(p.x, p.y) } else { path.line_to(p.x, p.y) }
            }
            path.close();
        }
        let Some(path) = path.finish() else { return };
        let mut paint = Paint::default();
        let [_, r, g, b] = color.to_be_bytes();
        paint.set_color_rgba8(r, g, b, 255);
        let (width, scale) = (self.frame.width_px, self.frame.scale);
        let height = self.rgba.len() as u32 / 4 / width;
        let mut pixmap = PixmapMut::from_bytes(self.rgba, width, height).expect("whole rows");
        let place = Transform::from_scale(scale, scale)
            .post_translate(-(self.left as f32), -(self.top as f32));
        pixmap.fill_path(&path, &paint, FillRule::Winding, place, None);
    }

    fn block(&mut self, rect: &Rect, color: u32) {
        let [left, top, right, bottom] = self.frame.pixels(rect);
        let wide = self.frame.width_px as usize;
        let [left, right] = [left, right].map(|x| x.saturating_sub(self.left).min(wide));
        let rows = top..bottom;

        let [_, r, g, b] = color.to_be_bytes();
        let row = self.frame.width_px as usize * 4;
        for (i, line) in self.rgba.chunks_exact_mut(row).enumerate() {
            if rows.contains(&(self.top + i)) {
                for pixel in line[left * 4..right * 4].chunks_exact_mut(4) {
                    pixel.copy_from_slice(&[r, g, b, 255]);
                }
            }
        }
    }
}
