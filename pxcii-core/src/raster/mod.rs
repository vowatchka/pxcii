//! Turning a character grid into a picture.
//!
//! Two families of cells need no font: the block characters `░▒▓█` fill quarters of the cell and
//! braille fills its 2x4 dots, both by plain integer geometry. Every other character comes from
//! the font, drawn without antialiasing so the borders of the cells stay sharp.

mod font;

#[cfg(test)]
mod tests;

use crate::decode::MAX_PIXELS;
use crate::encode::Warning;
use crate::error::PxciiError;
use crate::image::RgbaImage;
use crate::render::{ramp::BRAILLE_BITS, Grid, Rgb};

pub use font::FontSpec;

/// Quarters of a cell inked by a block character, in the order the bit masks count them.
const QUADRANTS: [(u32, u32); 4] = [(0, 0), (1, 1), (1, 0), (0, 1)];

/// Everything [`rasterize`] needs besides the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RasterSpec<'a> {
    /// Size of one character cell in pixels.
    pub cell: (u32, u32),
    /// Font for characters that are neither blocks nor braille; `None` uses the built-in font,
    /// sized to the cell height.
    pub font: Option<&'a FontSpec>,
    /// Colour behind the characters.
    pub bg: Rgb,
}

/// Rasterized picture and the limitations met on the way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rasterized {
    /// The picture: `cols * cell.0` by `rows * cell.1` pixels.
    pub image: RgbaImage,
    /// Limitations that changed the picture.
    pub warnings: Vec<Warning>,
}

/// Draws every cell of `grid` as a `spec.cell.0` x `spec.cell.1` rectangle of pixels.
///
/// A character outside the font is drawn as `?` and reported as [`Warning::RasterNeedsFont`].
///
/// # Errors
///
/// Returns [`PxciiError::DimensionLimit`] when the picture would hold more than
/// [`MAX_PIXELS`] pixels or a side would not fit `u32`; the size comes from caller-supplied
/// values, so it is checked before anything is allocated.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]
pub fn rasterize(grid: &Grid, spec: &RasterSpec<'_>) -> Result<Rasterized, PxciiError> {
    let (cell_w, cell_h) = spec.cell;
    let (width, height) = picture_size(grid, spec.cell)?;
    let mut canvas = Canvas::new(width, height, spec.bg);
    let mut glyphs = font::Glyphs::new(spec.font, cell_h);
    let baseline = glyphs.baseline();
    let mut missing = false;
    let across = grid.cols() as usize;
    for (index, cell) in grid.cells().iter().enumerate() {
        let (x, y) = (
            (index % across) as u32 * cell_w,
            (index / across) as u32 * cell_h,
        );
        if let Some(mask) = blocks(cell.ch) {
            for (bit, &(sx, sy)) in QUADRANTS.iter().enumerate() {
                if mask & (1 << bit) != 0 {
                    let (x0, x1) = band(sx, 2, cell_w);
                    let (y0, y1) = band(sy, 2, cell_h);
                    canvas.fill(x + x0, y + y0, x1 - x0, y1 - y0, cell.fg);
                }
            }
        } else if let Some(mask) = braille(cell.ch) {
            for (dot, &bit) in BRAILLE_BITS.iter().enumerate() {
                if mask & (1 << bit) != 0 {
                    let (x0, x1) = band(dot as u32 % 2, 2, cell_w);
                    let (y0, y1) = band(dot as u32 / 2, 4, cell_h);
                    canvas.fill(x + x0, y + y0, x1 - x0, y1 - y0, cell.fg);
                }
            }
        } else {
            let glyph = if glyphs.covers(cell.ch) {
                cell.ch
            } else {
                missing = true;
                '?'
            };
            let bitmap = glyphs.mask(glyph);
            for row in 0..bitmap.height {
                let top = baseline + bitmap.top + row as i32;
                for column in 0..bitmap.width {
                    let inked = bitmap.ink[(row * bitmap.width + column) as usize];
                    let left = bitmap.left + column as i32;
                    if inked && top >= 0 && left >= 0 {
                        canvas.paint(x + left as u32, y + top as u32, cell.fg);
                    }
                }
            }
        }
    }
    let mut warnings = Vec::new();
    if missing {
        warnings.push(Warning::RasterNeedsFont);
    }
    Ok(Rasterized {
        image: canvas.finish(),
        warnings,
    })
}

/// Pixel size of the picture for `cell`, or the error the caller gets instead of a huge buffer.
fn picture_size(grid: &Grid, (cell_w, cell_h): (u32, u32)) -> Result<(u32, u32), PxciiError> {
    let width = u64::from(grid.cols()) * u64::from(cell_w);
    let height = u64::from(grid.rows()) * u64::from(cell_h);
    let sides = u32::try_from(width).ok().zip(u32::try_from(height).ok());
    if let Some((width, height)) = sides {
        // Both sides fit `u32`, so their product fits `u64`.
        if u64::from(width) * u64::from(height) <= MAX_PIXELS {
            return Ok((width, height));
        }
    }
    let clamp = |side: u64| u32::try_from(side).unwrap_or(u32::MAX);
    Err(PxciiError::DimensionLimit {
        w: clamp(width),
        h: clamp(height),
    })
}

/// Bit mask of the quarters inked by a block character, lightest first as the ramp lists them.
fn blocks(ch: char) -> Option<u32> {
    match ch {
        '░' => Some(0b0001),
        '▒' => Some(0b0011),
        '▓' => Some(0b0111),
        '█' => Some(0b1111),
        _ => None,
    }
}

/// Bit mask of the dots of a braille character, or `None` for any other character.
fn braille(ch: char) -> Option<u32> {
    let code = ch as u32;
    (0x2800..=0x28FF).contains(&code).then(|| code - 0x2800)
}

/// Half-open pixel range of part `index` out of `parts` along a side of `total` pixels.
fn band(index: u32, parts: u32, total: u32) -> (u32, u32) {
    (total * index / parts, total * (index + 1) / parts)
}

/// Pixels of the picture under construction.
struct Canvas {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

impl Canvas {
    /// A picture of the given size filled with `bg`.
    fn new(width: u32, height: u32, bg: Rgb) -> Self {
        let pixel = [bg.r, bg.g, bg.b, u8::MAX];
        let count = width as usize * height as usize;
        let mut data = Vec::with_capacity(count * 4);
        for _ in 0..count {
            data.extend_from_slice(&pixel);
        }
        Self {
            width,
            height,
            data,
        }
    }

    /// Paints one pixel, ignoring coordinates outside the picture.
    fn paint(&mut self, x: u32, y: u32, colour: Rgb) {
        if x < self.width && y < self.height {
            let offset = (y as usize * self.width as usize + x as usize) * 4;
            self.data[offset..offset + 4].copy_from_slice(&[colour.r, colour.g, colour.b, u8::MAX]);
        }
    }

    /// Paints a filled rectangle, clipped to the picture.
    fn fill(&mut self, x: u32, y: u32, width: u32, height: u32, colour: Rgb) {
        for row in 0..height {
            for column in 0..width {
                self.paint(x + column, y + row, colour);
            }
        }
    }

    /// The finished picture.
    fn finish(self) -> RgbaImage {
        RgbaImage::new(self.width, self.height, self.data).expect("the canvas matches its size")
    }
}
