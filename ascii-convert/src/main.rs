//! Convierte SVG, PNG o JPG a arte ASCII combinando brillo y bordes.
//! Uso: ascii-convert <entrada> <salida.txt> <columnas> <filas>

use std::{error::Error, fs, path::Path};

use image::{Rgba, RgbaImage, imageops};
use resvg::{tiny_skia, usvg};

/// Píxeles por celda: una celda de terminal es el doble de alta que de ancha.
const CELL_W: u32 = 8;
const CELL_H: u32 = 16;
const RAMP: &[u8] = b" .:-=+*#%@";
/// Contraste mínimo dentro de una celda para dibujarla como borde.
const EDGE_THRESHOLD: f32 = 0.05;

struct Luma {
    width: usize,
    height: usize,
    data: Vec<f32>,
}

impl Luma {
    fn from_rgba(image: &RgbaImage) -> Self {
        // El fondo transparente se toma como negro.
        let data = image
            .pixels()
            .map(|Rgba([r, g, b, a])| {
                let light = 0.2126 * *r as f32 + 0.7152 * *g as f32 + 0.0722 * *b as f32;
                light / 255.0 * (*a as f32 / 255.0)
            })
            .collect();
        Self {
            width: image.width() as usize,
            height: image.height() as usize,
            data,
        }
    }

    fn at(&self, x: isize, y: isize) -> f32 {
        let x = x.clamp(0, self.width as isize - 1) as usize;
        let y = y.clamp(0, self.height as isize - 1) as usize;
        self.data[y * self.width + x]
    }

    /// Estira el contraste para usar toda la rampa.
    fn normalize(&mut self) {
        let max = self.data.iter().copied().fold(0.0_f32, f32::max);
        if max > 0.0 {
            self.data.iter_mut().for_each(|v| *v /= max);
        }
    }
}

fn load_svg(path: &Path, width: u32, height: u32) -> Result<RgbaImage, Box<dyn Error>> {
    // Sin fuentes cargadas: el texto dentro de un SVG no se dibuja; hay que pasarlo a trazados.
    let resolvers = usvg::Resolvers::default();
    let tree = usvg::Tree::from_data(&fs::read(path)?, &usvg::Options::default(), &resolvers)?;
    let size = tree.size();
    let scale = (width as f32 / size.width()).min(height as f32 / size.height());
    let dx = (width as f32 - size.width() * scale) / 2.0;
    let dy = (height as f32 - size.height() * scale) / 2.0;
    let mut pixmap = tiny_skia::Pixmap::new(width, height).ok_or("tamaño inválido")?;
    let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Ok(RgbaImage::from_fn(width, height, |x, y| {
        let c = pixmap
            .pixel(x, y)
            .expect("píxel dentro del lienzo")
            .demultiply();
        Rgba([c.red(), c.green(), c.blue(), c.alpha()])
    }))
}

fn load_raster(path: &Path, width: u32, height: u32) -> Result<RgbaImage, Box<dyn Error>> {
    let source = image::open(path)?.into_rgba8();
    let scale = (width as f32 / source.width() as f32).min(height as f32 / source.height() as f32);
    let w = ((source.width() as f32 * scale) as u32).max(1);
    let h = ((source.height() as f32 * scale) as u32).max(1);
    let resized = imageops::resize(&source, w, h, imageops::FilterType::Triangle);
    let mut canvas = RgbaImage::new(width, height);
    imageops::overlay(
        &mut canvas,
        &resized,
        ((width - w) / 2).into(),
        ((height - h) / 2).into(),
    );
    Ok(canvas)
}

fn cell_char(luma: &Luma, col: u32, row: u32) -> char {
    let (x0, y0) = ((col * CELL_W) as isize, (row * CELL_H) as isize);
    let (mut sum, mut xx, mut yy, mut xy, mut weighted_y) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for y in 0..CELL_H as isize {
        for x in 0..CELL_W as isize {
            let (px, py) = (x0 + x, y0 + y);
            sum += luma.at(px, py);
            let gx = luma.at(px + 1, py) - luma.at(px - 1, py);
            let gy = luma.at(px, py + 1) - luma.at(px, py - 1);
            xx += gx * gx;
            yy += gy * gy;
            xy += gx * gy;
            weighted_y += (gx * gx + gy * gy) * y as f32;
        }
    }
    let energy = xx + yy;
    let coherence = ((xx - yy).powi(2) + 4.0 * xy * xy).sqrt() / energy.max(1e-6);
    if (energy / CELL_H as f32).sqrt() > EDGE_THRESHOLD && coherence > 0.6 {
        // Ángulo del gradiente; el borde corre perpendicular a él.
        let angle = (0.5 * (2.0 * xy).atan2(xx - yy)).to_degrees();
        return match angle {
            a if a.abs() < 22.5 => '|',
            a if a.abs() > 67.5 => {
                if weighted_y / energy > CELL_H as f32 * 0.65 {
                    '_'
                } else {
                    '-'
                }
            }
            a if a > 0.0 => '/',
            _ => '\\',
        };
    }
    let mean = sum / (CELL_W * CELL_H) as f32;
    RAMP[(mean * (RAMP.len() - 1) as f32).round() as usize] as char
}

fn to_ascii(image: &RgbaImage, cols: u32, rows: u32) -> String {
    let mut luma = Luma::from_rgba(image);
    luma.normalize();
    let mut out = String::new();
    for row in 0..rows {
        let line: String = (0..cols).map(|col| cell_char(&luma, col, row)).collect();
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, output, cols, rows] = args.as_slice() else {
        return Err("uso: ascii-convert <entrada> <salida.txt> <columnas> <filas>".into());
    };
    let (cols, rows): (u32, u32) = (cols.parse()?, rows.parse()?);
    if !(1..=500).contains(&cols) || !(1..=500).contains(&rows) {
        return Err("columnas y filas deben estar entre 1 y 500".into());
    }
    let input = Path::new(input);
    let is_svg = input
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    let load = if is_svg { load_svg } else { load_raster };
    let image = load(input, cols * CELL_W, rows * CELL_H)?;
    fs::write(output, to_ascii(&image, cols, rows))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(f: impl Fn(u32, u32) -> bool) -> String {
        let image = RgbaImage::from_fn(CELL_W, CELL_H, |x, y| {
            let v = if f(x, y) { 255 } else { 0 };
            Rgba([v, v, v, 255])
        });
        to_ascii(&image, 1, 1)
    }

    #[test]
    fn edges_follow_their_direction() {
        assert_eq!(split(|x, _| x >= 4), "|\n");
        assert_eq!(split(|_, y| y >= 8), "-\n");
        assert_eq!(split(|x, y| x + y >= 11), "/\n");
        assert_eq!(split(|x, y| x + 4 >= y), "\\\n");
    }

    #[test]
    fn flat_areas_use_the_ramp() {
        assert_eq!(split(|_, _| true), "@\n");
        assert_eq!(split(|_, _| false), "\n");
    }
}
