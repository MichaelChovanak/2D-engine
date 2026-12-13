//! Golden-image checks: compare a rendered canvas with a PNG committed to the repository.
//!
//! - Missing golden, or `OCTET_BLESS=1` set: the canvas is written as the new golden and the
//!   check passes. Review the PNG before committing it.
//! - Mismatch: `<name>.actual.png` and `<name>.diff.png` (differing pixels in magenta) are
//!   written next to the golden and the check fails with the count of differing pixels.

use crate::Canvas;
use octet_core::Rgba;
use std::path::Path;

pub fn check(canvas: &Canvas, golden: &Path) -> Result<(), String> {
    let bless = std::env::var("OCTET_BLESS").is_ok_and(|v| v == "1");
    if bless || !golden.exists() {
        canvas.write_png(golden, 1).map_err(|e| format!("{}: {e}", golden.display()))?;
        eprintln!("wrote golden {}", golden.display());
        return Ok(());
    }
    let expected = read_png(golden)?;
    if expected.width() != canvas.width() || expected.height() != canvas.height() {
        return Err(format!(
            "{}: size {}x{} but canvas is {}x{}",
            golden.display(),
            expected.width(),
            expected.height(),
            canvas.width(),
            canvas.height()
        ));
    }
    let mut diff = Canvas::new(canvas.width(), canvas.height());
    let mut count = 0;
    for (i, (a, b)) in canvas.pixels().iter().zip(expected.pixels()).enumerate() {
        let (x, y) = ((i as u32 % canvas.width()) as i32, (i as u32 / canvas.width()) as i32);
        if (a.r, a.g, a.b) != (b.r, b.g, b.b) {
            count += 1;
            diff.set(x, y, Rgba::rgb(255, 0, 255));
        } else {
            let g = ((a.r as u32 + a.g as u32 + a.b as u32) / 6) as u8;
            diff.set(x, y, Rgba::rgb(g, g, g));
        }
    }
    if count == 0 {
        return Ok(());
    }
    let stem = golden.with_extension("");
    let actual = stem.with_extension("actual.png");
    let diff_path = stem.with_extension("diff.png");
    let _ = canvas.write_png(&actual, 1);
    let _ = diff.write_png(&diff_path, 1);
    Err(format!(
        "{count} pixels differ from {}; see {} and {}. If the change is intended, rerun with OCTET_BLESS=1.",
        golden.display(),
        actual.display(),
        diff_path.display()
    ))
}

/// Reads an 8-bit RGB or RGBA PNG into a canvas.
pub fn read_png(path: &Path) -> Result<Canvas, String> {
    let err = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let file = std::fs::File::open(path).map_err(|e| err(&e))?;
    let decoder = png::Decoder::new(std::io::BufReader::new(file));
    let mut reader = decoder.read_info().map_err(|e| err(&e))?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or_else(|| err(&"image too large"))?];
    let info = reader.next_frame(&mut buf).map_err(|e| err(&e))?;
    let channels = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        other => return Err(err(&format!("unsupported color type {other:?}"))),
    };
    if info.bit_depth != png::BitDepth::Eight {
        return Err(err(&"only 8-bit PNGs are supported"));
    }
    let mut c = Canvas::new(info.width, info.height);
    for y in 0..info.height {
        for x in 0..info.width {
            let i = ((y * info.width + x) * channels) as usize;
            c.set(x as i32, y as i32, Rgba::rgb(buf[i], buf[i + 1], buf[i + 2]));
        }
    }
    Ok(c)
}
