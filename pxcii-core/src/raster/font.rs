//! One-bit glyph masks of the built-in font or of a font supplied by the caller.

use std::collections::HashMap;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};

/// `JetBrains Mono` embedded into the library, so the binary, the desktop window and the Python
/// extension carry the font inside themselves. License: `assets/fonts/OFL.txt`, see `NOTICE`.
const BUILT_IN: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf");

/// Coverage at or above which a pixel is inked: the font is drawn without antialiasing,
/// otherwise the borders of the characters blur.
const INK: f32 = 0.35;

/// A font replacing the built-in one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontSpec {
    /// Font file contents, borrowed for the whole rasterization.
    pub data: &'static [u8],
    /// Font size in pixels, measured as the ascent plus descent of the line box.
    pub px: u32,
}

/// Mask of one glyph: which pixels of its box are inked, and where the box sits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Bitmap {
    /// Horizontal offset of the box from the pen position.
    pub(crate) left: i32,
    /// Vertical offset of the box top from the baseline, negative above it.
    pub(crate) top: i32,
    /// Box width in pixels.
    pub(crate) width: u32,
    /// Box height in pixels.
    pub(crate) height: u32,
    /// Inked pixels, row by row.
    pub(crate) ink: Vec<bool>,
}

impl Bitmap {
    /// A mask without pixels, for characters whose outline is empty.
    fn blank() -> Self {
        Self {
            left: 0,
            top: 0,
            width: 0,
            height: 0,
            ink: Vec::new(),
        }
    }
}

/// Glyphs of one font at one size, with a mask cache for the duration of one rasterization.
pub(crate) struct Glyphs {
    font: FontRef<'static>,
    px: u32,
    masks: HashMap<char, Bitmap>,
}

impl Glyphs {
    /// Parses the caller's font, or falls back to the built-in one when there is none or its
    /// data is not a font.
    ///
    /// The built-in font is sized to the cell: its ascent plus descent fills the cell height,
    /// and its advance stays inside the usual half-a-cell width.
    pub(crate) fn new(spec: Option<&FontSpec>, cell_height: u32) -> Self {
        let fallback = || {
            let px = cell_height.max(1);
            let font = FontRef::try_from_slice(BUILT_IN).expect("the embedded font parses");
            (font, px)
        };
        let (font, px) = match spec {
            Some(spec) => FontRef::try_from_slice(spec.data)
                .map_or_else(|_| fallback(), |font| (font, spec.px)),
            None => fallback(),
        };
        Self {
            font,
            px,
            masks: HashMap::new(),
        }
    }

    /// Whether the font has a glyph for `ch`: missing characters map to `.notdef`.
    pub(crate) fn covers(&self, ch: char) -> bool {
        self.font.glyph_id(ch).0 != 0
    }

    /// Distance from the top of a cell to the baseline.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    pub(crate) fn baseline(&self) -> i32 {
        self.font
            .as_scaled(PxScale::from(self.px as f32))
            .ascent()
            .round() as i32
    }

    /// Mask of `ch`, rendered on first use and kept until the rasterization ends.
    pub(crate) fn mask(&mut self, ch: char) -> &Bitmap {
        let Self { font, px, masks } = self;
        masks.entry(ch).or_insert_with(|| render(font, *px, ch))
    }
}

/// Rasterizes one glyph at `px` and thresholds its coverage.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn render(font: &FontRef<'static>, px: u32, ch: char) -> Bitmap {
    let glyph = font.glyph_id(ch).with_scale(PxScale::from(px as f32));
    let Some(outlined) = font.outline_glyph(glyph) else {
        return Bitmap::blank();
    };
    let bounds = outlined.px_bounds();
    let (width, height) = (bounds.width() as u32, bounds.height() as u32);
    let mut ink = vec![false; width as usize * height as usize];
    outlined.draw(|x, y, coverage| {
        if coverage >= INK {
            ink[y as usize * width as usize + x as usize] = true;
        }
    });
    Bitmap {
        left: bounds.min.x as i32,
        top: bounds.min.y as i32,
        width,
        height,
        ink,
    }
}
