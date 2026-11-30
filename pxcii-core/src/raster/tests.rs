//! Rasterizer tests: the geometry of block and braille cells, the font masks and the golden
//! picture.

use crate::encode::{encode, EncodeOptions};
use crate::format::Format;
use crate::image::RgbaImage;
use crate::render::{Cell, ColorMode, Dither, Grid, Ramp, RenderOptions, Rgb};

use super::{rasterize, FontSpec, RasterSpec};

/// The embedded font file, read again so a test can pass it as a caller-supplied font.
const FONT: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf");

/// Source of the golden picture.
const PNG: &[u8] = include_bytes!("../../../fixtures/gradient.png");

/// Golden picture written by `xtask gen-fixtures`.
const RASTER_GOLDEN: &[u8] = include_bytes!("../../../fixtures/golden/raster-blocks.png");

/// Well visible foreground used by most tests.
const FG: Rgb = Rgb {
    r: 10,
    g: 200,
    b: 30,
};

/// Background used by most tests.
const BG: Rgb = Rgb { r: 0, g: 0, b: 0 };

/// A grid holding `cells` row by row, coloured for a monochrome terminal.
fn grid(cols: u32, rows: u32, cells: &[char]) -> Grid {
    let cells = cells
        .iter()
        .map(|&ch| Cell {
            ch,
            fg: FG,
            bg: None,
        })
        .collect();
    Grid::new(cols, rows, ColorMode::Mono, cells)
}

/// A spec with the built-in font and the colours the tests use.
fn spec(cell: (u32, u32)) -> RasterSpec<'static> {
    RasterSpec {
        cell,
        font: None,
        bg: BG,
    }
}

/// Colour of the pixel at `(x, y)`.
fn pixel(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let offset = (y as usize * image.width() as usize + x as usize) * 4;
    let raw = image.as_raw();
    [
        raw[offset],
        raw[offset + 1],
        raw[offset + 2],
        raw[offset + 3],
    ]
}

/// Number of pixels of `image` painted in the foreground colour.
fn painted(image: &RgbaImage) -> usize {
    image
        .as_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[..3] == [FG.r, FG.g, FG.b])
        .count()
}

#[test]
fn a_full_block_paints_every_pixel_of_its_cell() {
    let result = rasterize(&grid(1, 1, &['█']), &spec((4, 4))).expect("the picture rasterizes");
    assert_eq!(result.image.width(), 4);
    assert_eq!(result.image.height(), 4);
    assert_eq!(result.warnings, vec![]);
    for y in 0..4 {
        for x in 0..4 {
            assert_eq!(
                pixel(&result.image, x, y),
                [FG.r, FG.g, FG.b, 255],
                "{x},{y}"
            );
        }
    }
}

#[test]
fn shading_blocks_paint_a_quarter_a_half_and_three_quarters() {
    for (ch, quarters) in [('░', 1), ('▒', 2), ('▓', 3)] {
        let result = rasterize(&grid(1, 1, &[ch]), &spec((4, 4))).expect("the picture rasterizes");
        assert_eq!(painted(&result.image), quarters * 4, "{ch}");
    }
}

#[test]
fn braille_lights_the_dots_of_its_character() {
    // U+2801 is the top-left dot only, U+28FF is all eight.
    let single =
        rasterize(&grid(1, 1, &['\u{2801}']), &spec((4, 8))).expect("the picture rasterizes");
    assert_eq!(painted(&single.image), 2 * 2, "one dot out of eight");
    assert_eq!(pixel(&single.image, 0, 0), [FG.r, FG.g, FG.b, 255]);
    let all = rasterize(&grid(1, 1, &['\u{28FF}']), &spec((4, 8))).expect("the picture rasterizes");
    assert_eq!(painted(&all.image), 4 * 8);
}

#[test]
fn a_space_leaves_the_background() {
    let result = rasterize(&grid(1, 1, &[' ']), &spec((8, 16))).expect("the picture rasterizes");
    assert_eq!(painted(&result.image), 0);
    assert_eq!(pixel(&result.image, 3, 7), [BG.r, BG.g, BG.b, 255]);
    assert_eq!(result.warnings, vec![]);
}

#[test]
fn every_ascii_ramp_glyph_draws_some_ink() {
    let glyphs = Ramp::Ascii.glyphs();
    assert_eq!(glyphs.len(), 10);
    for ch in glyphs {
        let result = rasterize(&grid(1, 1, &[ch]), &spec((8, 16))).expect("the picture rasterizes");
        if ch == ' ' {
            assert_eq!(painted(&result.image), 0, "the space is blank");
        } else {
            assert!(painted(&result.image) > 0, "{ch:?} draws nothing");
        }
    }
}

#[test]
fn a_character_outside_the_font_is_drawn_as_a_question_mark() {
    let missing = rasterize(&grid(1, 1, &['漢']), &spec((8, 16))).expect("the picture rasterizes");
    let question = rasterize(&grid(1, 1, &['?']), &spec((8, 16))).expect("the picture rasterizes");
    assert_eq!(missing.warnings, vec![crate::Warning::RasterNeedsFont]);
    assert_eq!(missing.image, question.image);
}

#[test]
fn a_broken_font_falls_back_to_the_built_in_one() {
    let broken = FontSpec {
        data: b"not a font at all",
        px: 16,
    };
    let spec = RasterSpec {
        cell: (8, 16),
        font: Some(&broken),
        bg: BG,
    };
    let result = rasterize(&grid(1, 1, &['#']), &spec).expect("the picture rasterizes");
    assert_eq!(
        result.image,
        rasterize(&grid(1, 1, &['#']), &self::spec((8, 16)))
            .expect("the picture rasterizes")
            .image
    );
}

#[test]
fn a_font_supplied_by_the_caller_is_used() {
    let small = FontSpec { data: FONT, px: 8 };
    let spec = RasterSpec {
        cell: (8, 16),
        font: Some(&small),
        bg: BG,
    };
    let supplied = rasterize(&grid(1, 1, &['#']), &spec).expect("the picture rasterizes");
    let built_in =
        rasterize(&grid(1, 1, &['#']), &self::spec((8, 16))).expect("the picture rasterizes");
    assert!(painted(&supplied.image) > 0);
    assert_ne!(supplied.image, built_in.image);
}

#[test]
fn a_glyph_larger_than_its_cell_is_clipped() {
    let huge = FontSpec { data: FONT, px: 64 };
    let spec = RasterSpec {
        cell: (8, 8),
        font: Some(&huge),
        bg: BG,
    };
    let result = rasterize(&grid(1, 1, &['#']), &spec).expect("the picture rasterizes");
    assert_eq!((result.image.width(), result.image.height()), (8, 8));
    assert_eq!(painted(&result.image), 0);
}

#[test]
fn a_picture_above_the_pixel_limit_is_rejected() {
    let grid = grid(2, 1, &['█', '█']);
    let error = rasterize(&grid, &spec((3_000_000_000, 1))).expect_err("cannot allocate");
    assert!(
        matches!(error, crate::PxciiError::DimensionLimit { w, h } if w == u32::MAX && h == 1),
        "{error:?}"
    );
    let error = rasterize(&grid, &spec((u32::MAX, u32::MAX))).expect_err("cannot allocate");
    assert!(
        error.to_string().contains("outside the supported range"),
        "{error}"
    );
}

#[test]
fn the_golden_blocks_picture_matches_the_committed_file() {
    let options = RenderOptions {
        cols: 10,
        color: ColorMode::Mono,
        ramp: Ramp::Blocks,
        dither: Dither::None,
        cell_aspect: 0.4,
    };
    let grid = crate::render_bytes(PNG, &options).expect("the fixture renders");
    assert_eq!((grid.cols(), grid.rows()), (10, 4));
    let result = rasterize(&grid, &spec((8, 16))).expect("the picture rasterizes");
    let expected = crate::decode(RASTER_GOLDEN).expect("the golden picture decodes");
    assert_eq!(
        (result.image.width(), result.image.height()),
        (expected.width(), expected.height())
    );
    assert_eq!(result.image.as_raw(), expected.as_raw());
}

#[test]
fn a_picture_roundtrips_through_png() {
    let grid = grid(3, 2, &['█', '░', '▒', '▓', ' ', '█']);
    let result = rasterize(&grid, &spec((5, 7))).expect("the picture rasterizes");
    let encoded = encode(&result.image, Format::Png, &EncodeOptions::default()).expect("encodes");
    let decoded = crate::decode(&encoded.bytes).expect("decodes");
    assert_eq!((decoded.width(), decoded.height()), (15, 14));
    assert_eq!(decoded, result.image);
}
