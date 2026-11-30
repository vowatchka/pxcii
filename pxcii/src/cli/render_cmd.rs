//! `pxcii [render] <INPUT>`: renders an image as pseudo-graphics.

use std::path::PathBuf;

use clap::{Args, ValueEnum};
use pxcii_core::{
    encode, rasterize, render_bytes, to_ansi, to_text, ColorMode, Dither, EncodeOptions, Format,
    PxciiError, Ramp, RasterSpec, RenderOptions, Rgb, DEFAULT_CELL_ASPECT, DEFAULT_COLS,
};

use crate::cli::{console, output, report, Failure};

/// Arguments of the default `render` subcommand.
#[derive(Debug, Args)]
pub(crate) struct RenderArgs {
    /// Image to render.
    #[arg(value_name = "INPUT")]
    input: PathBuf,
    /// Write the result to a file instead of stdout; `-` means stdout.
    #[arg(short, long, value_name = "PATH")]
    output: Option<PathBuf>,
    /// Width of the character grid in characters.
    #[arg(long, value_name = "COLS", default_value_t = DEFAULT_COLS)]
    cols: u32,
    /// How the characters are coloured.
    #[arg(long, value_enum)]
    color: Option<ColorArg>,
    /// Alias for `--color mono`.
    #[arg(long, conflicts_with = "color")]
    mono: bool,
    /// Glyphs that stand for brightness.
    #[arg(long, value_enum, default_value_t = RampArg::Ascii)]
    ramp: RampArg,
    /// How brightness is spread over the ramp levels.
    #[arg(long, value_enum, default_value_t = DitherArg::None)]
    dither: DitherArg,
    /// Width of a character cell divided by its height.
    #[arg(long, value_name = "RATIO", default_value_t = DEFAULT_CELL_ASPECT)]
    aspect: f32,
    /// Size of one character cell in pixels when the picture is written as an image.
    #[arg(long, value_name = "WxH", default_value = "8x16", value_parser = cell_arg)]
    cell: (u32, u32),
    /// Image format of the output; taken from the `-o` extension when absent.
    #[arg(long, value_name = "EXT", value_parser = format_arg)]
    format: Option<Format>,
    /// Overwrite an existing output file.
    #[arg(long)]
    force: bool,
}

/// `--color` values of the core [`ColorMode`].
#[derive(Debug, Clone, Copy, ValueEnum)]
enum ColorArg {
    /// 24-bit colour.
    #[value(name = "truecolor")]
    TrueColor,
    /// The 256-colour xterm palette.
    #[value(name = "256")]
    Ansi256,
    /// Characters without escape sequences.
    #[value(name = "mono")]
    Mono,
}

/// `--ramp` values of the core [`Ramp`].
#[derive(Debug, Clone, Copy, ValueEnum)]
enum RampArg {
    /// `@%#*+=-:. `
    Ascii,
    /// `░▒▓█`
    Blocks,
    /// Two by four dots per cell.
    Braille,
}

/// `--dither` values of the core [`Dither`].
#[derive(Debug, Clone, Copy, ValueEnum)]
enum DitherArg {
    /// No dithering.
    #[value(name = "none")]
    None,
    /// Floyd–Steinberg error diffusion.
    #[value(name = "fs")]
    FloydSteinberg,
    /// Bayer 8x8 ordered dithering.
    #[value(name = "ordered")]
    Ordered,
}

impl From<ColorArg> for ColorMode {
    fn from(value: ColorArg) -> Self {
        match value {
            ColorArg::TrueColor => Self::TrueColor,
            ColorArg::Ansi256 => Self::Ansi256,
            ColorArg::Mono => Self::Mono,
        }
    }
}

impl From<RampArg> for Ramp {
    fn from(value: RampArg) -> Self {
        match value {
            RampArg::Ascii => Self::Ascii,
            RampArg::Blocks => Self::Blocks,
            RampArg::Braille => Self::Braille,
        }
    }
}

impl From<DitherArg> for Dither {
    fn from(value: DitherArg) -> Self {
        match value {
            DitherArg::None => Self::None,
            DitherArg::FloydSteinberg => Self::FloydSteinberg,
            DitherArg::Ordered => Self::Ordered,
        }
    }
}

/// Parses a `--format` extension into a supported [`Format`].
fn format_arg(extension: &str) -> Result<Format, String> {
    Format::from_ext(extension).ok_or_else(|| format!("unknown image format `{extension}`"))
}

/// Parses a `--cell` size written as `WxH`, both sides at least one pixel.
fn cell_arg(text: &str) -> Result<(u32, u32), String> {
    let error = || format!("expected a cell like `8x16`, got `{text}`");
    let (width, height) = text.split_once('x').ok_or_else(error)?;
    let width: u32 = width.parse().map_err(|_| error())?;
    let height: u32 = height.parse().map_err(|_| error())?;
    if width == 0 || height == 0 {
        return Err(error());
    }
    Ok((width, height))
}

/// Maps a core error to the exit code of the command.
fn failure(error: &PxciiError) -> Failure {
    match error {
        PxciiError::UnsupportedFormat => Failure::unsupported(error.to_string()),
        _ => Failure::input(error.to_string()),
    }
}

/// Renders `args.input` to stdout or to a file.
pub(crate) fn run(args: &RenderArgs) -> Result<(), Failure> {
    let options = RenderOptions {
        cols: args.cols,
        color: if args.mono {
            ColorMode::Mono
        } else {
            args.color.map_or(ColorMode::TrueColor, Into::into)
        },
        ramp: args.ramp.into(),
        dither: args.dither.into(),
        cell_aspect: args.aspect,
    };
    let target = output::resolve(args.output.as_deref(), args.format);
    let bytes = std::fs::read(&args.input).map_err(|error| {
        Failure::input(format!("cannot read {}: {error}", args.input.display()))
    })?;
    let grid = render_bytes(&bytes, &options).map_err(|error| failure(&error))?;
    match target {
        output::Target::Stdout => {
            console::enable_ansi();
            output::write_stdout(to_ansi(&grid).as_bytes())
        }
        output::Target::Text(path) => output::write_text(&path, &to_text(&grid), args.force),
        output::Target::Image { path, format } => {
            let spec = RasterSpec {
                cell: args.cell,
                font: None,
                bg: Rgb { r: 0, g: 0, b: 0 },
            };
            let picture = rasterize(&grid, &spec)
                .map_err(|error| failure(&error))?
                .image;
            let encoded = encode(&picture, format, &EncodeOptions::default())
                .map_err(|error| failure(&error))?;
            report::hints(&encoded.warnings);
            match path {
                Some(path) => output::write_file(&path, &encoded.bytes, args.force),
                None => output::write_stdout(&encoded.bytes),
            }
        }
    }
}
