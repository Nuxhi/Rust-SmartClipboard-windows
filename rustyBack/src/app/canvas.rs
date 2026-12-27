//! Dessiner des formes arrondies aux bords lissés, pour l'icône et le menu.
//!
//! Aucun appel à Windows : on remplit simplement un tableau de pixels.
//! Les couleurs sont au format 0xAARRGGBB (AA = opacité).

pub struct Canvas<'a> {
    pub pixels: &'a mut [u32],
    pub width: usize,
}

#[derive(Clone, Copy)]
pub struct Shape {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// Arrondi des coins (la moitié de la hauteur donne un rond ou une pilule).
    pub radius: f32,
}

impl Canvas<'_> {
    pub fn fill(&mut self, shape: Shape, color: u32) {
        let height = self.pixels.len() / self.width;
        let columns = pixel_range(shape.x, shape.width, self.width);
        for y in pixel_range(shape.y, shape.height, height) {
            for x in columns.clone() {
                let coverage = shape.coverage(x as f32 + 0.5, y as f32 + 0.5);
                let pixel = &mut self.pixels[y * self.width + x];
                *pixel = blend(*pixel, color, coverage);
            }
        }
    }
}

/// Les pixels touchés par une forme, sans sortir de l'image.
fn pixel_range(start: f32, length: f32, limit: usize) -> std::ops::Range<usize> {
    let first = start.floor().max(0.0) as usize;
    let last = (start + length).ceil().max(0.0) as usize;
    first..last.min(limit)
}

impl Shape {
    /// Part du pixel recouverte par la forme, de 0 (dehors) à 1 (dedans).
    /// Les valeurs intermédiaires, sur le bord, donnent l'aspect lisse.
    fn coverage(&self, x: f32, y: f32) -> f32 {
        let (half_width, half_height) = (self.width / 2.0, self.height / 2.0);
        let dx = (x - self.x - half_width).abs() - half_width + self.radius;
        let dy = (y - self.y - half_height).abs() - half_height + self.radius;
        // Distance jusqu'au bord : négative à l'intérieur.
        let distance = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - self.radius;
        (0.5 - distance).clamp(0.0, 1.0)
    }
}

/// Pose `color` par-dessus `under`.
fn blend(under: u32, color: u32, coverage: f32) -> u32 {
    let channel = |value: u32, shift: u32| ((value >> shift) & 0xFF) as f32;
    let top = channel(color, 24) / 255.0 * coverage;
    let bottom = channel(under, 24) / 255.0 * (1.0 - top);
    let alpha = top + bottom;
    if alpha == 0.0 {
        return under;
    }
    let mix = |shift| {
        let value = (channel(color, shift) * top + channel(under, shift) * bottom) / alpha;
        (value.round() as u32) << shift
    };
    ((alpha * 255.0).round() as u32) << 24 | mix(16) | mix(8) | mix(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: u32 = 0xFFFF_0000;

    fn draw(radius: f32) -> [u32; 100] {
        let mut pixels = [0; 100];
        let shape = Shape {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 10.0,
            radius,
        };
        Canvas {
            pixels: &mut pixels,
            width: 10,
        }
        .fill(shape, RED);
        pixels
    }

    #[test]
    fn square_fills_everything() {
        assert!(draw(0.0).iter().all(|&p| p == RED));
    }

    #[test]
    fn round_corners_are_empty() {
        let pixels = draw(5.0);
        assert_eq!(pixels[0], 0);
        assert_eq!(pixels[99], 0);
        assert_eq!(pixels[55], RED);
    }

    #[test]
    fn drawing_outside_does_not_crash() {
        let mut pixels = [0; 100];
        let shape = Shape {
            x: -5.0,
            y: 8.0,
            width: 50.0,
            height: 50.0,
            radius: 2.0,
        };
        Canvas {
            pixels: &mut pixels,
            width: 10,
        }
        .fill(shape, RED);
        assert_eq!(pixels[99], RED);
    }
}
