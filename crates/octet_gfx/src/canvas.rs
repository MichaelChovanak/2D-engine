use octet_core::{IVec2, Rect, Rgba};
use std::io::BufWriter;
use std::path::Path;

/// A fixed-size RGBA framebuffer in virtual pixels.
///
/// All draw calls are clipped to the canvas and shifted by [`Canvas::origin`], which is how
/// screen shake and cameras work: set the origin, draw, reset it.
#[derive(Clone)]
pub struct Canvas {
    width: i32,
    height: i32,
    pixels: Vec<Rgba>,
    /// Added to every coordinate passed to a draw call.
    pub origin: IVec2,
}

impl Canvas {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width: width as i32,
            height: height as i32,
            pixels: vec![Rgba::BLACK; (width * height) as usize],
            origin: IVec2::ZERO,
        }
    }

    pub fn width(&self) -> u32 {
        self.width as u32
    }
    pub fn height(&self) -> u32 {
        self.height as u32
    }
    pub fn size(&self) -> IVec2 {
        IVec2::new(self.width, self.height)
    }
    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.width, self.height)
    }

    /// Raw pixels, row-major, for upload or inspection.
    pub fn pixels(&self) -> &[Rgba] {
        &self.pixels
    }

    /// Pixel bytes in RGBA8 order, row-major.
    pub fn as_rgba8(&self) -> Vec<u8> {
        self.pixels.iter().flat_map(|c| [c.r, c.g, c.b, 255]).collect()
    }

    pub fn clear(&mut self, color: Rgba) {
        self.pixels.fill(color);
    }

    /// Reads a pixel in absolute canvas coordinates (ignores `origin`).
    pub fn get(&self, x: i32, y: i32) -> Option<Rgba> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        Some(self.pixels[(y * self.width + x) as usize])
    }

    /// Sets one pixel. Transparent colors are skipped.
    #[inline]
    pub fn set(&mut self, x: i32, y: i32, color: Rgba) {
        if color.is_transparent() {
            return;
        }
        let x = x + self.origin.x;
        let y = y + self.origin.y;
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        self.pixels[(y * self.width + x) as usize] = color;
    }

    pub fn fill_rect(&mut self, r: Rect, color: Rgba) {
        if color.is_transparent() {
            return;
        }
        let r = r.offset(self.origin).intersect(&self.bounds());
        for y in r.y..r.bottom() {
            let row = (y * self.width) as usize;
            self.pixels[row + r.x as usize..row + r.right() as usize].fill(color);
        }
    }

    /// One-pixel outline just inside `r`.
    pub fn rect_outline(&mut self, r: Rect, color: Rgba) {
        if r.is_empty() {
            return;
        }
        self.hline(r.x, r.right() - 1, r.y, color);
        self.hline(r.x, r.right() - 1, r.bottom() - 1, color);
        self.vline(r.x, r.y, r.bottom() - 1, color);
        self.vline(r.right() - 1, r.y, r.bottom() - 1, color);
    }

    /// Horizontal line from `x0` to `x1` inclusive.
    pub fn hline(&mut self, x0: i32, x1: i32, y: i32, color: Rgba) {
        let (a, b) = (x0.min(x1), x0.max(x1));
        self.fill_rect(Rect::new(a, y, b - a + 1, 1), color);
    }

    /// Vertical line from `y0` to `y1` inclusive.
    pub fn vline(&mut self, x: i32, y0: i32, y1: i32, color: Rgba) {
        let (a, b) = (y0.min(y1), y0.max(y1));
        self.fill_rect(Rect::new(x, a, 1, b - a + 1), color);
    }

    /// Bresenham line, endpoints inclusive.
    pub fn line(&mut self, from: IVec2, to: IVec2, color: Rgba) {
        let (mut x, mut y) = (from.x, from.y);
        let dx = (to.x - x).abs();
        let dy = -(to.y - y).abs();
        let sx = if x < to.x { 1 } else { -1 };
        let sy = if y < to.y { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.set(x, y, color);
            if x == to.x && y == to.y {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    /// Writes the canvas to a PNG at `scale`x size (nearest neighbour). For screenshots and
    /// visual checks in tests.
    pub fn write_png(&self, path: &Path, scale: u32) -> std::io::Result<()> {
        let scale = scale.max(1);
        let (w, h) = (self.width() * scale, self.height() * scale);
        let mut data = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let c = self.pixels[((y / scale) * self.width() + x / scale) as usize];
                data.extend_from_slice(&[c.r, c.g, c.b, 255]);
            }
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file = std::fs::File::create(path)?;
        let mut enc = png::Encoder::new(BufWriter::new(file), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().map_err(std::io::Error::other)?;
        writer.write_image_data(&data).map_err(std::io::Error::other)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_are_clipped() {
        let mut c = Canvas::new(4, 4);
        c.fill_rect(Rect::new(-2, -2, 10, 3), Rgba::WHITE);
        assert_eq!(c.get(0, 0), Some(Rgba::WHITE));
        assert_eq!(c.get(3, 0), Some(Rgba::WHITE));
        assert_eq!(c.get(0, 1), Rgba::BLACK.into());
        c.set(99, 99, Rgba::WHITE); // no panic
    }

    #[test]
    fn origin_shifts_draws() {
        let mut c = Canvas::new(4, 4);
        c.origin = IVec2::new(1, 2);
        c.set(0, 0, Rgba::WHITE);
        assert_eq!(c.get(1, 2), Some(Rgba::WHITE));
    }

    #[test]
    fn line_hits_both_endpoints() {
        let mut c = Canvas::new(8, 8);
        c.line(IVec2::new(1, 1), IVec2::new(6, 4), Rgba::WHITE);
        assert_eq!(c.get(1, 1), Some(Rgba::WHITE));
        assert_eq!(c.get(6, 4), Some(Rgba::WHITE));
    }
}
