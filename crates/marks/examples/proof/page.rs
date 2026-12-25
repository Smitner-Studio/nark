//! The made-up shop page, drawn here so that no real screen is ever in a picture.

use marks::Picture;
use tiny_skia::{Color, FillRule, IntSize, Paint, Path, PathBuilder, Pixmap, Transform};
use ttf_parser::{Face, OutlineBuilder};

pub const WIDTH: f32 = 1312.0;
pub const HEIGHT: f32 = 688.0;

const INK: u32 = 0x23313A;
const SOFT: u32 = 0x5E6C74;
const LINE: u32 = 0xDDE3E4;

enum Align {
    Left,
    Middle,
    Right,
}

struct Page {
    pixmap: Pixmap,
    scale: f32,
    regular: Face<'static>,
    bold: Face<'static>,
}

pub fn shop(scale: f32) -> Picture {
    let mut page = Page::new(WIDTH, HEIGHT, scale);
    page.order();
    page.delivery();
    page.done()
}

/// The page of crates/nark/src/film.rs. All of it stands where the film looks, and large.
pub fn film(scale: f32) -> Picture {
    let mut page = Page::new(1600.0, 1000.0, scale);
    page.basket();
    page.done()
}

impl Page {
    fn new(width: f32, height: f32, scale: f32) -> Page {
        let size = IntSize::from_wh((width * scale) as u32, (height * scale) as u32).unwrap();
        let mut pixmap = Pixmap::new(size.width(), size.height()).unwrap();
        pixmap.fill(Color::from_rgba8(0xE9, 0xED, 0xED, 255));
        let face = |bytes| Face::parse(bytes, 0).unwrap();
        Page {
            pixmap,
            scale,
            regular: face(include_bytes!("../../font/worksans-400.ttf")),
            bold: face(include_bytes!("../../font/worksans-700.ttf")),
        }
    }

    fn done(self) -> Picture {
        let (width, height) = (self.pixmap.width(), self.pixmap.height());
        Picture::new(width, height, self.scale, self.pixmap.take()).unwrap()
    }

    fn basket(&mut self) {
        use Align::{Left, Middle, Right};
        self.block([984.0, 116.0, 592.0, 372.0], 12.0, 0xFFFFFF);
        self.text((1024.0, 152.0), 28.0, "Your order", true, INK, Left);
        let rows = [
            (202.0, "Blue cup", "18.00"),
            (240.0, "Tea plate", "12.00"),
            (278.0, "Milk jug", "24.00"),
        ];
        for (y, item, price) in rows {
            self.block([1008.0, y - 26.0, 544.0, 1.0], 0.0, LINE);
            self.text((1024.0, y), 22.0, item, false, INK, Left);
            self.text((1536.0, y), 22.0, price, false, INK, Right);
        }
        self.block([1008.0, 314.0, 544.0, 44.0], 8.0, 0xE9EDED);
        self.text((1024.0, 344.0), 24.0, "Total", true, INK, Left);
        self.text((1536.0, 344.0), 24.0, "45.00", true, INK, Right);
        self.block([1488.0, 388.0, 64.0, 24.0], 5.0, 0x2E6A5A);
        self.text((1520.0, 404.5), 12.0, "Pay now", true, 0xFFFFFF, Middle);
    }

    fn order(&mut self) {
        use Align::{Left, Right};
        self.block([36.0, 36.0, 796.0, 616.0], 12.0, 0xFFFFFF);
        self.text((76.0, 107.0), 36.0, "Order 1042", true, INK, Left);
        let rows = [
            (176.0, "Item", "How many", "Price", SOFT),
            (249.0, "Blue cup", "2", "18.00", INK),
            (329.0, "Tea plate", "1", "12.00", INK),
            (409.0, "Milk jug", "1", "24.00", INK),
        ];
        for (y, item, count, price, color) in rows {
            self.text((76.0, y), 24.0, item, false, color, Left);
            self.text((632.0, y), 24.0, count, false, color, Right);
            self.text((792.0, y), 24.0, price, false, color, Right);
        }
        for y in [200.0, 280.0, 360.0] {
            self.block([76.0, y, 716.0, 1.0], 0.0, LINE);
        }
        self.block([76.0, 440.0, 716.0, 2.0], 0.0, INK);
        self.text((76.0, 497.0), 24.0, "Total", true, INK, Left);
        self.text((792.0, 497.0), 24.0, "45.00", true, INK, Right);
    }

    fn delivery(&mut self) {
        self.block([860.0, 36.0, 416.0, 616.0], 12.0, 0xFFFFFF);
        self.text((900.0, 107.0), 36.0, "Delivery", true, INK, Align::Left);
        let rows = [
            (176.0, "Day", "Friday"),
            (249.0, "Time", "10:00 to 12:00"),
            (329.0, "Ring at", "Bakery"),
        ];
        for (y, name, value) in rows {
            self.text((900.0, y), 24.0, name, false, SOFT, Align::Left);
            self.text((1236.0, y), 24.0, value, false, INK, Align::Right);
        }
        for y in [200.0, 280.0] {
            self.block([900.0, y, 336.0, 1.0], 0.0, LINE);
        }
        self.block([1128.0, 578.0, 108.0, 34.0], 6.0, 0x2E6A5A);
        self.text((1182.0, 600.5), 16.0, "Print label", true, 0xFFFFFF, Align::Middle);
    }

    fn block(&mut self, [x, y, w, h]: [f32; 4], r: f32, color: u32) {
        let mut path = PathBuilder::new();
        path.move_to(x + r, y);
        path.line_to(x + w - r, y);
        path.quad_to(x + w, y, x + w, y + r);
        path.line_to(x + w, y + h - r);
        path.quad_to(x + w, y + h, x + w - r, y + h);
        path.line_to(x + r, y + h);
        path.quad_to(x, y + h, x, y + h - r);
        path.line_to(x, y + r);
        path.quad_to(x, y, x + r, y);
        path.close();
        self.fill(&path.finish().unwrap(), color);
    }

    fn text(&mut self, at: (f32, f32), size: f32, text: &str, bold: bool, color: u32, to: Align) {
        let face = if bold { &self.bold } else { &self.regular };
        let glyphs: Vec<_> = text.chars().map(|c| face.glyph_index(c).unwrap()).collect();
        let k = size / f32::from(face.units_per_em());
        let advance = |id| f32::from(face.glyph_hor_advance(id).unwrap()) * k;
        let width: f32 = glyphs.iter().map(|&id| advance(id)).sum();
        let start = match to {
            Align::Left => at.0,
            Align::Middle => at.0 - width / 2.0,
            Align::Right => at.0 - width,
        };
        let mut letters = Letters { path: PathBuilder::new(), x: start, y: at.1, k };
        for id in glyphs {
            face.outline_glyph(id, &mut letters);
            letters.x += advance(id);
        }
        self.fill(&letters.path.finish().unwrap(), color);
    }

    fn fill(&mut self, path: &Path, color: u32) {
        let [_, r, g, b] = color.to_be_bytes();
        let mut paint = Paint::default();
        paint.set_color_rgba8(r, g, b, 255);
        let scale = Transform::from_scale(self.scale, self.scale);
        self.pixmap.fill_path(path, &paint, FillRule::Winding, scale, None);
    }
}

struct Letters {
    path: PathBuilder,
    x: f32,
    y: f32,
    k: f32,
}

impl Letters {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x * self.k, self.y - y * self.k)
    }
}

impl OutlineBuilder for Letters {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.path.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.path.line_to(x, y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let ((x1, y1), (x, y)) = (self.at(x1, y1), self.at(x, y));
        self.path.quad_to(x1, y1, x, y);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let ((x1, y1), (x2, y2), (x, y)) = (self.at(x1, y1), self.at(x2, y2), self.at(x, y));
        self.path.cubic_to(x1, y1, x2, y2, x, y);
    }

    fn close(&mut self) {
        self.path.close();
    }
}
