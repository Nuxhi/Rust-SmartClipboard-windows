//! Dessiner des formes arrondies aux bords lissés, pour l'icône, le menu et le HUD.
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
        self.paint(shape, color, |x, y| shape.coverage(x, y));
    }

    /// Pose une couleur sur chaque pixel de `area`, selon la part que `coverage`
    /// donne pour son centre.
    fn paint(&mut self, area: Shape, color: u32, coverage: impl Fn(f32, f32) -> f32) {
        let height = self.pixels.len() / self.width;
        let columns = pixel_range(area.x, area.width, self.width);
        // À l'intérieur d'une forme, les pixels voisins sont presque tous
        // pareils : on réutilise le dernier mélange au lieu de le recalculer.
        let mut last = (0, 0.0, 0);
        for y in pixel_range(area.y, area.height, height) {
            for x in columns.clone() {
                let pixel = &mut self.pixels[y * self.width + x];
                let part = coverage(x as f32 + 0.5, y as f32 + 0.5);
                if part == 0.0 {
                    continue;
                }
                if (last.0, last.1) != (*pixel, part) {
                    last = (*pixel, part, blend(*pixel, color, part));
                }
                *pixel = last.2;
            }
        }
    }

    /// Le contour d'une forme, dessiné à l'intérieur de son bord.
    pub fn stroke(&mut self, shape: Shape, thickness: f32, color: u32) {
        let inside = Shape {
            x: shape.x + thickness,
            y: shape.y + thickness,
            width: shape.width - 2.0 * thickness,
            height: shape.height - 2.0 * thickness,
            radius: (shape.radius - thickness).max(0.0),
        };
        self.paint(shape, color, |x, y| {
            shape.coverage(x, y) - inside.coverage(x, y)
        });
    }

    /// Pose une couleur à travers un masque de la taille de l'image, où chaque
    /// pixel va de 0 (rien) à 255 (tout). Sert aux textes sur fond transparent.
    pub fn fill_mask(&mut self, mask: &[u8], area: Shape, color: u32) {
        let width = self.width;
        self.paint(area, color, |x, y| {
            f32::from(mask[y as usize * width + x as usize]) / 255.0
        });
    }

    /// Le format attendu par Windows pour une fenêtre transparente : chaque
    /// couleur est déjà multipliée par son opacité.
    pub fn premultiply(&mut self) {
        for pixel in self.pixels.iter_mut() {
            let [alpha, red, green, blue] = pixel.to_be_bytes();
            let scale = |value: u8| (u16::from(value) * u16::from(alpha) / 255) as u8;
            *pixel = u32::from_be_bytes([alpha, scale(red), scale(green), scale(blue)]);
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
        let (corner_x, corner_y) = (dx.max(0.0), dy.max(0.0));
        let corner = (corner_x * corner_x + corner_y * corner_y).sqrt(); // plus rapide que hypot
        let distance = corner + dx.max(dy).min(0.0) - self.radius;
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
    fn stroke_leaves_the_inside_empty() {
        let mut pixels = [0; 100];
        let shape = Shape {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 10.0,
            radius: 0.0,
        };
        let mut canvas = Canvas {
            pixels: &mut pixels,
            width: 10,
        };
        canvas.stroke(shape, 1.0, RED);
        assert_eq!(pixels[5], RED);
        assert_eq!(pixels[55], 0);
    }

    #[test]
    fn mask_and_opacity() {
        let mut pixels = [0; 4];
        let row = Shape {
            x: 0.0,
            y: 0.0,
            width: 4.0,
            height: 1.0,
            radius: 0.0,
        };
        let mut canvas = Canvas {
            pixels: &mut pixels,
            width: 4,
        };
        canvas.fill_mask(&[0, 255, 128, 0], row, RED);
        canvas.premultiply();
        assert_eq!(pixels, [0, RED, 0x8080_0000, 0]);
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
