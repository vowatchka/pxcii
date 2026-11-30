//! End-to-end tests of the `pxcii` binary: exit codes, stdout, stderr and output files.

use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use predicates::prelude::*;

/// Path of a fixture in the workspace, not of the test binary.
fn fixture(name: &str) -> PathBuf {
    workspace().join("fixtures").join(name)
}

/// Root of the workspace, one level above the `pxcii` crate.
fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crate lives inside the workspace")
        .to_path_buf()
}

/// Empty directory under `target/` for the files a test writes.
fn scratch(name: &str) -> PathBuf {
    let directory = workspace().join("target").join("cli-tests").join(name);
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("scratch directory");
    directory
}

/// The binary under test.
fn pxcii() -> Command {
    Command::cargo_bin("pxcii").expect("the binary is built")
}

#[test]
fn a_path_without_a_subcommand_prints_ansi() {
    pxcii()
        .arg(fixture("gradient.png"))
        .assert()
        .success()
        .stdout(predicate::str::contains("\u{1b}[38;2;"));
}

#[test]
fn the_render_subcommand_is_the_default_one() {
    let default = pxcii().arg(fixture("gradient.png")).output().expect("run");
    let explicit = pxcii()
        .args(["render"])
        .arg(fixture("gradient.png"))
        .output()
        .expect("run");
    assert!(default.status.success());
    assert_eq!(default.stdout, explicit.stdout);
}

#[test]
fn mono_has_no_escape_sequences() {
    let mono = pxcii()
        .arg(fixture("gradient.png"))
        .arg("--mono")
        .output()
        .expect("run");
    let colour = pxcii()
        .arg(fixture("gradient.png"))
        .args(["--color", "mono"])
        .output()
        .expect("run");
    assert!(mono.status.success());
    assert_eq!(mono.stdout, colour.stdout);
    assert!(!String::from_utf8_lossy(&mono.stdout).contains('\u{1b}'));
}

#[test]
fn mono_conflicts_with_a_colour_mode() {
    pxcii()
        .arg(fixture("gradient.png"))
        .args(["--mono", "--color", "truecolor"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("cannot be used with"));
}

#[test]
fn a_text_file_holds_plain_lines_of_exactly_cols_characters() {
    let output = scratch("text").join("art.txt");
    pxcii()
        .arg(fixture("gradient.png"))
        .args(["--cols", "40", "-o"])
        .arg(&output)
        .assert()
        .success();
    let text = fs::read_to_string(&output).expect("the output file is written");
    assert!(!text.contains('\u{1b}'), "a text file has no escapes");
    assert_ne!(text, "", "the text file is not empty");
    assert!(
        text.lines().all(|line| line.chars().count() == 40),
        "every line is 40 characters wide:\n{text}"
    );
}

#[test]
fn a_dash_writes_to_stdout() {
    pxcii()
        .arg(fixture("gradient.png"))
        .args(["-o", "-"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\u{1b}["));
}

#[test]
fn a_missing_input_exits_with_one() {
    pxcii()
        .arg("no-such-image.png")
        .assert()
        .code(1)
        .stderr(predicate::str::contains("cannot read"));
}

#[test]
fn a_directory_as_input_exits_with_one() {
    pxcii()
        .arg(workspace().join("fixtures"))
        .assert()
        .code(1)
        .stderr(predicate::str::contains("cannot read"));
}

#[test]
fn an_unsupported_format_exits_with_three() {
    pxcii()
        .arg(workspace().join("Cargo.toml"))
        .assert()
        .code(3)
        .stderr(predicate::str::contains("unsupported image format"));
}

#[test]
fn a_corrupt_image_exits_with_one() {
    let input = scratch("corrupt").join("broken.png");
    fs::write(&input, b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR").expect("write the input");
    pxcii()
        .arg(&input)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("corrupt"));
}

#[test]
fn an_image_extension_writes_a_picture() {
    let output = scratch("image").join("art.png");
    pxcii()
        .arg(fixture("gradient.png"))
        .args(["--cols", "40", "-o"])
        .arg(&output)
        .assert()
        .success();
    let bytes = fs::read(&output).expect("the picture is written");
    let image = pxcii_core::decode(&bytes).expect("the picture decodes");
    assert_eq!((image.width(), image.height()), (40 * 8, 20 * 16));
}

#[test]
fn an_empty_grid_cannot_be_written_as_an_image() {
    let output = scratch("empty").join("art.png");
    pxcii()
        .arg(fixture("gradient.png"))
        .args(["--cols", "0", "-o"])
        .arg(&output)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("outside the supported range"));
    assert!(!output.exists(), "no empty picture is written");
}

#[test]
fn a_cell_above_the_pixel_limit_is_an_input_error() {
    for cell in ["3000000000x1", "4294967295x1", "100000x100000"] {
        let output = scratch("huge-cell").join("art.png");
        pxcii()
            .arg(fixture("gradient.png"))
            .args(["--cols", "2", "--cell", cell, "-o"])
            .arg(&output)
            .assert()
            .code(1)
            .stderr(predicate::str::contains("outside the supported range"));
        assert!(!output.exists(), "no picture is written for {cell}");
    }
}

#[test]
fn the_cell_size_sets_the_pixel_size() {
    let output = scratch("cell").join("art.png");
    pxcii()
        .arg(fixture("gradient.png"))
        .args(["--cols", "4", "--cell", "3x5", "-o"])
        .arg(&output)
        .assert()
        .success();
    let bytes = fs::read(&output).expect("the picture is written");
    let image = pxcii_core::decode(&bytes).expect("the picture decodes");
    assert_eq!((image.width(), image.height()), (4 * 3, 2 * 5));
}

#[test]
fn an_explicit_format_writes_the_picture_to_stdout() {
    let output = pxcii()
        .arg(fixture("gradient.png"))
        .args(["--cols", "4", "--format", "png"])
        .output()
        .expect("run");
    assert!(output.status.success());
    assert_eq!(&output.stdout[..8], b"\x89PNG\r\n\x1a\n");
}

#[test]
fn an_explicit_jpeg_format_prints_the_hint() {
    let output = pxcii()
        .arg(fixture("gradient.png"))
        .args(["--cols", "4", "--format", "jpeg"])
        .output()
        .expect("run");
    assert!(output.status.success());
    assert_eq!(&output.stdout[..2], b"\xff\xd8");
    assert!(String::from_utf8_lossy(&output.stderr).contains("hint: JPEG output is lossy"));
}

#[test]
fn an_explicit_png_format_has_no_hint() {
    pxcii()
        .arg(fixture("gradient.png"))
        .args(["--format", "png"])
        .assert()
        .success()
        .stderr(predicate::str::contains("hint:").not());
}

#[test]
fn unknown_values_are_usage_errors() {
    for args in [
        ["--ramp", "nope"],
        ["--color", "sepia"],
        ["--dither", "random"],
        ["--format", "heic"],
        ["--aspect", "wide"],
        ["--cols", "many"],
        ["--cell", "8"],
        ["--cell", "ax8"],
        ["--cell", "8xb"],
        ["--cell", "0x8"],
        ["--cell", "8x0"],
    ] {
        pxcii()
            .arg(fixture("gradient.png"))
            .args(args)
            .assert()
            .code(2);
    }
}

#[test]
fn every_render_option_is_accepted() {
    for args in [
        ["--color", "truecolor"],
        ["--color", "256"],
        ["--color", "mono"],
        ["--ramp", "blocks"],
        ["--ramp", "braille"],
        ["--dither", "fs"],
        ["--dither", "ordered"],
        ["--aspect", "1.0"],
        ["--cols", "20"],
        ["--cell", "1x2"],
        ["--cell", "16x32"],
    ] {
        pxcii()
            .arg(fixture("gradient.png"))
            .args(args)
            .assert()
            .success();
    }
}

#[test]
fn an_existing_output_needs_force() {
    let output = scratch("force").join("art.txt");
    fs::write(&output, "old contents").expect("write the existing file");
    pxcii()
        .arg(fixture("gradient.png"))
        .arg("-o")
        .arg(&output)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("already exists; pass --force"));
    pxcii()
        .arg(fixture("gradient.png"))
        .arg("-o")
        .arg(&output)
        .arg("--force")
        .assert()
        .success();
    let text = fs::read_to_string(&output).expect("the file is replaced");
    assert_ne!(text, "old contents");
}

#[test]
fn an_unwritable_output_exits_with_one() {
    let output = scratch("unwritable").join("missing").join("art.txt");
    pxcii()
        .arg(fixture("gradient.png"))
        .arg("-o")
        .arg(&output)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("cannot write"));
}

#[test]
fn a_closed_stdout_is_an_input_error() {
    // The render at this width is far larger than the pipe buffer, so the write fails as soon as
    // the reading end is dropped, which is exactly the branch that reports the error.
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_pxcii"))
        .args(["--cols", "2000"])
        .arg(fixture("gradient.png"))
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn the binary");
    drop(child.stdout.take());
    let output = child.wait_with_output().expect("wait for the binary");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot write to stdout"));
}

#[test]
fn desktop_and_serve_are_stubs() {
    pxcii()
        .arg("desktop")
        .assert()
        .code(1)
        .stderr(predicate::str::contains("stage 6"));
    pxcii()
        .arg("serve")
        .assert()
        .code(1)
        .stderr(predicate::str::contains("stage 7"));
}

#[test]
fn help_and_version_are_not_failures() {
    pxcii()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Usage"));
    pxcii()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains(env!("CARGO_PKG_VERSION")));
}
