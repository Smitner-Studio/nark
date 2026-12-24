//! How everything looks, and nothing else: sizes in points, colours 0xRRGGBB and always solid.
//! The picture that goes out is in [`sent`].

pub const ACCENT: u32 = 0xFE8019;
/// The ground of both columns, and the dark letters on the accent colour.
pub const INK: u32 = 0x1D2021;
pub const CARD: u32 = 0x282828;
pub const THIN_LINE: u32 = 0x3C3836;
pub const PAPER: u32 = 0xFBF1C7;
pub const BODY: u32 = 0xEBDBB2;
pub const MUTED: u32 = 0xA89984;
/// Only arrows and numbers have it.
pub const RING: u32 = 0xFFFFFF;

/// The outline of a region.
#[derive(Clone, Copy, Debug)]
pub struct Region {
    pub line: f32,
    pub color: u32,
}

pub const ACTIVE: Region = Region { line: 4.0, color: ACCENT };
pub const OTHER: Region = Region { line: 3.0, color: PAPER };

/// The number of a region in the picture that goes out: dark letters on the accent colour.
pub const PLATE: f32 = 34.0;
pub const PLATE_LETTERS: f32 = 20.0;

/// The dark line around the outline of every region.
pub const DARK_LINE: f32 = 1.5;
/// The outer corner of an outline.
pub const CORNER: f32 = 8.0;
/// The corners of a number's plate: upper left, upper right, lower right, lower left.
pub const PLATE_INSIDE: [f32; 4] = [4.0, 0.0, 8.0, 0.0];
pub const PLATE_OUTSIDE: [f32; 4] = [4.0; 4];
/// Left and right of a number too wide for a square plate.
pub const PLATE_EDGE: f32 = 8.0;
/// A region less wide or high than this has its number outside.
pub const NUMBER_INSIDE_FROM: f32 = 60.0;

/// The column in the picture that goes out.
pub mod sent {
    pub const WIDTH: f32 = 340.0;
    /// A chat shows a picture small. So the column grows with the picture beside it: it is as it
    /// stands here beside one of this width in points, and never more than so much larger.
    pub const BESIDE: f32 = 440.0;
    pub const LARGEST: f32 = 2.6;
    pub const SIDE: f32 = 32.0;
    pub const TOP: f32 = 24.0;
    pub const SIGN: f32 = 28.0;
    pub const SIGN_GAP: f32 = 10.0;
    pub const TITLE: f32 = 17.0;
    pub const TITLE_LINE: f32 = 26.0;
    pub const BELOW_TITLE: f32 = 18.0;
    /// Above and below a comment, up to the thin lines between them.
    pub const ROW_EDGE: f32 = 16.0;
    pub const THIN: f32 = 1.0;
    pub const PLATE: f32 = 28.0;
    pub const PLATE_CORNER: f32 = 5.0;
    pub const PLATE_LETTERS: f32 = 16.0;
    pub const GAP: f32 = 14.0;
    pub const TEXT: f32 = 17.0;
    pub const TEXT_LINE: f32 = 25.0;
    pub const FOOT: f32 = 14.0;
    pub const FOOT_LINE: f32 = 22.0;
}
