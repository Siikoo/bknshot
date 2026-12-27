use crate::Rect;

/// Mapa de bits RGBA8 con alfa **premultiplicado**.
#[derive(Clone, Debug, PartialEq)]
pub struct RasterImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl RasterImage {
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        assert_eq!(pixels.len(), width as usize * height as usize * 4, "buffer RGBA inconsistente");
        Self { width, height, pixels }
    }
    pub fn transparent(width: u32, height: u32) -> Self {
        Self::new(width, height, vec![0; width as usize * height as usize * 4])
    }
    pub fn bounds(&self) -> Rect {
        Rect::from_xywh(0.0, 0.0, self.width as f32, self.height as f32)
    }
    pub fn pixel(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return None;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        Some([self.pixels[i], self.pixels[i + 1], self.pixels[i + 2], self.pixels[i + 3]])
    }
    /// Recorta la zona pedida; lo que quede fuera de la imagen se descarta.
    pub fn crop(&self, rect: &Rect) -> Option<Self> {
        let r = rect.round().intersect(&self.bounds())?;
        let (x, y, w, h) =
            (r.min.x as usize, r.min.y as usize, r.width() as usize, r.height() as usize);
        let stride = self.width as usize * 4;
        let mut pixels = Vec::with_capacity(w * h * 4);
        for row in y..y + h {
            let start = row * stride + x * 4;
            pixels.extend_from_slice(&self.pixels[start..start + w * 4]);
        }
        Some(Self::new(w as u32, h as u32, pixels))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_takes_the_right_pixels_and_clamps() {
        let img = RasterImage::new(3, 2, (0..24).collect());
        let c = img.crop(&Rect::from_xywh(1.0, 1.0, 10.0, 10.0)).unwrap();
        assert_eq!((c.width, c.height), (2, 1));
        assert_eq!(c.pixels, (16..24).collect::<Vec<u8>>());
        assert!(img.crop(&Rect::from_xywh(5.0, 5.0, 2.0, 2.0)).is_none());
    }
}
