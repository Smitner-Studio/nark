//! `clicks FILE.png SCALE X,Y ...`: the region that a click at each place, in points, makes on this
//! picture, one to a line: left, top, width and height in pixels.

use flow::place::clicked;
use marks::edges::Edges;
use marks::{Picture, point};

const USAGE: &str = "clicks FILE.png SCALE X,Y ...";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [file, scale, clicks @ ..] = &args[..] else { return Err(USAGE.into()) };
    let scale: f32 = scale.parse()?;
    let image = image::open(file)?.into_rgba8();
    let (width, height) = image.dimensions();
    let picture = Picture::new(width, height, scale, image.into_raw()).ok_or(USAGE)?;
    let edges = Edges::find(&picture);
    for click in clicks {
        let (x, y) = click.split_once(',').ok_or(USAGE)?;
        let at = point(x.parse()?, y.parse()?);
        let r = clicked(edges.box_at(at), at, picture.frame());
        let [x, y, wide, high] = [r.x, r.y, r.width, r.height].map(|v| (v * scale).round());
        println!("{x} {y} {wide} {high}");
    }
    Ok(())
}
