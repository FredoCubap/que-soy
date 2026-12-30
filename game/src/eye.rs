//! El ojo al otro lado de la ventana. Aparece cuando se ha callado demasiado, sale de la ventana
//! si uno se queda quieto y se cierra en cuanto se abre la puerta. Sigue al cursor.
//!
//! La estética se inspira en los ojos ASCII de @heidi.ascii; el dibujo y el código son propios.

use ratatui::{buffer::Buffer, layout::Rect, style::Color};

use crate::{
    app::App,
    console, glitch,
    view::{Art, dim, put},
};

const BONE: Color = Color::Rgb(228, 216, 200);
const CRIMSON: Color = Color::Rgb(240, 38, 32);
const VEIN: Color = Color::Rgb(190, 40, 42);
const SKIN: Color = Color::Rgb(150, 34, 36);
const BLOOD: Color = Color::Rgb(165, 12, 18);
/// El brillo es el verde de su monitor: lo que lo vigila mira la misma pantalla.
const GLINT: Color = Color::Rgb(190, 255, 215);

const FIBERS: &[u8] = b".:-=+*#%@";
const WHITES: &[u8] = b"01#$%&@=+";
const SKIN_RAMP: &[u8] = b"  ..::-=";

/// Medidas del ojo. La unidad es el ancho de una celda; una fila vale dos.
#[derive(Clone, Copy)]
struct Shape {
    center: (f32, f32),
    half_width: f32,
    half_height: f32,
    iris: f32,
    clip: Rect,
}

impl Shape {
    /// En el cristal de abajo, donde el marco no lo cruza y la cabeza de él no lo tapa.
    fn in_window(scene: &Art) -> Self {
        let unit = scene.width() as f32 / 1280.0;
        Self {
            center: scene.point(636.0, 232.0),
            half_width: 110.0 * unit,
            half_height: 84.0 * unit,
            iris: 50.0 * unit,
            clip: scene.rect((576.0, 30.0), (796.0, 306.0)),
        }
    }

    fn covering(area: Rect) -> Self {
        let half_height = area.height as f32 * 0.8;
        Self {
            center: (area.width as f32 / 2.0, area.height as f32 / 2.0),
            half_width: (area.width as f32 * 0.47).min(half_height * 2.6),
            half_height,
            iris: half_height * 0.74,
            clip: area,
        }
    }

    fn between(from: Self, to: Self, t: f32) -> Self {
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        let edge = |a: u16, b: u16| lerp(a as f32, b as f32).round() as u16;
        let (left, top) = (edge(from.clip.x, to.clip.x), edge(from.clip.y, to.clip.y));
        let right = edge(from.clip.right(), to.clip.right());
        let bottom = edge(from.clip.bottom(), to.clip.bottom());
        Self {
            center: (
                lerp(from.center.0, to.center.0),
                lerp(from.center.1, to.center.1),
            ),
            half_width: lerp(from.half_width, to.half_width),
            half_height: lerp(from.half_height, to.half_height),
            iris: lerp(from.iris, to.iris),
            clip: Rect::new(left, top, right - left, bottom - top),
        }
    }

    /// Cuánto se aparta el iris del centro para mirar al cursor, sin salirse del ojo.
    fn gaze(&self, app: &App, screen: Rect) -> (f32, f32) {
        let reach = (self.half_width * 0.52, self.half_height * 0.5);
        let Some((x, y)) = app.look() else {
            // Sin mouse: lo mira a él y, al tocar una tecla, a ti.
            let sway = (app.now.as_secs_f32() * 0.7).sin();
            return match app.watching_player() {
                true => (-reach.0 * 0.15, reach.1 * 0.1),
                false => (reach.0 * (0.15 + 0.05 * sway), -reach.1 * 0.2),
            };
        };
        let (x, y) = (x * screen.width as f32, y * screen.height as f32);
        let (dx, dy) = (x - self.center.0, (y - self.center.1) * 2.0);
        let far = (dx / reach.0).hypot(dy / reach.1).max(1.0);
        (dx / far, dy / far)
    }
}

/// El cristal donde está el ojo, si se abrió lo bastante para que el ruido no lo toque.
/// Termina antes de la cara de él, que sí se descompone.
pub fn clear_area(scene: &Art, app: &App) -> Option<Rect> {
    (app.eye_open() > 0.2).then(|| scene.rect((576.0, 156.0), (692.0, 306.0)))
}

/// Asomado a la ventana: el marco y él quedan delante.
pub fn draw_in_window(buf: &mut Buffer, scene: &Art, app: &App) {
    if app.eye_open() > 0.05 {
        paint(buf, Shape::in_window(scene), app, false);
    }
}

/// Fuera de la ventana, por encima de todo menos el texto, con la terminal debajo.
pub fn draw_looming(buf: &mut Buffer, scene: &Art, area: Rect, app: &App) {
    let t = app.loom();
    if t == 0.0 {
        return;
    }
    let rows = console::rows(area);
    let above = Rect {
        height: area.height - rows,
        ..area
    };
    let shape = Shape::between(Shape::in_window(scene), Shape::covering(above), t);
    paint(buf, shape, app, true);
    // La terminal sube desde el borde de abajo.
    let height = (rows as f32 * t).round() as u16;
    let panel = Rect::new(area.x, area.bottom() - height, area.width, height);
    console::draw(buf, panel, app);
    blood(buf, &shape, app, area);
}

fn paint(buf: &mut Buffer, mut shape: Shape, app: &App, in_front: bool) {
    // Con `raw`, late con el bombo.
    shape.half_height *= 1.0 + 0.1 * app.kick();
    shape.iris *= 1.0 + 0.14 * app.kick();
    let open = app.eye_open();
    let gaze = shape.gaze(app, buf.area);
    let clip = shape.clip.intersection(buf.area);
    for y in clip.top()..clip.bottom() {
        for x in clip.left()..clip.right() {
            if !in_front && buf[(x, y)].symbol() != " " {
                continue;
            }
            let dx = x as f32 + 0.5 - shape.center.0;
            let dy = (y as f32 + 0.5 - shape.center.1) * 2.0;
            let across = dx / shape.half_width;
            let arch = (1.0 - across * across).max(0.0).powf(0.8);
            // El párpado de abajo es más plano.
            let lid = shape.half_height * open * arch * if dy > 0.0 { 0.85 } else { 1.0 };
            let inside = lid - dy.abs();
            let grain = glitch::hash(x as u64, y as u64, 31);
            if inside > 0.0 {
                let shade =
                    arch.sqrt() * (0.45 + 0.55 * (inside / shape.half_height * 4.0).min(1.0));
                let (ch, color) = eyeball(&shape, app, dx - gaze.0, dy - gaze.1, shade, grain);
                put(buf, x, y, ch, color);
            } else if in_front {
                let (ch, color) = skin(-inside, grain);
                put(buf, x, y, ch, color);
            }
        }
    }
}

/// Un punto del globo, medido desde el centro del iris.
fn eyeball(shape: &Shape, app: &App, dx: f32, dy: f32, shade: f32, grain: u64) -> (char, Color) {
    let distance = dx.hypot(dy);
    let angle = dy.atan2(dx);
    let t = distance / shape.iris;

    let glint = (dx / shape.iris + 0.36).hypot(dy / shape.iris + 0.4);
    if glint < 0.15 {
        return ('@', GLINT);
    }
    // Redonda cuando te mueves; se rasga cuando te quedas quieto.
    let slit = app.slit();
    let pupil = shape.iris * (0.36 + 0.03 * (app.now.as_secs_f32() * 1.9).sin());
    let (wide, tall) = (pupil * (1.0 - 0.62 * slit), pupil * (1.0 + 1.1 * slit));
    let hole = (dx / wide).hypot(dy / tall);
    if hole < 1.0 {
        return (' ', CRIMSON);
    }
    if t < 1.0 {
        let fiber = 0.5 + 0.5 * (angle * 21.0 + 2.5 * (angle * 5.0).sin() + t * 4.0).sin();
        let rim = (1.0 - (hole - 1.0) * 2.5).max(0.0);
        let limbus = if t > 0.86 { 0.35 } else { 1.0 };
        let light = ((0.3 + 0.4 * fiber + 0.5 * rim) * limbus).min(1.0);
        let step = (light * (FIBERS.len() - 1) as f32).round() as usize;
        return (FIBERS[step] as char, dim(CRIMSON, 0.25 + 0.75 * light));
    }
    // Las venas van pegadas al globo: giran con la mirada y se cargan lejos del iris.
    let wander = 1.4 * (t * 5.0 + angle * 3.0).sin() + 0.6 * (t * 11.0).sin();
    let ridge = (angle * 8.0 + wander).sin().abs();
    if t > 1.2 && ridge < 0.05 + 0.07 * (t - 1.2) && !grain.is_multiple_of(6) {
        let ch = if grain & 8 == 0 { '+' } else { '=' };
        return (ch, dim(VEIN, 0.5 + 0.5 * shade));
    }
    (
        WHITES[(grain >> 8) as usize % WHITES.len()] as char,
        dim(BONE, shade),
    )
}

/// Piel a oscuras alrededor, con pliegues que se marcan cerca del párpado.
fn skin(gap: f32, grain: u64) -> (char, Color) {
    let near = (-gap / 9.0).exp();
    let fold = 0.5 + 0.5 * (gap * 0.9).sin();
    let noise = (grain % 100) as f32 / 100.0;
    let light = 0.2 + 0.8 * near * fold;
    let step = (light * noise * 1.3 * (SKIN_RAMP.len() - 1) as f32) as usize;
    let ch = SKIN_RAMP[step.min(SKIN_RAMP.len() - 1)] as char;
    (ch, dim(SKIN, 0.35 + 0.65 * light))
}

/// Hilos que bajan despacio del párpado, también sobre la terminal.
fn blood(buf: &mut Buffer, shape: &Shape, app: &App, area: Rect) {
    let open = app.eye_open();
    const DROPS: [(f32, f32, f32); 5] = [
        (-0.44, 2.0, 0.9),
        (-0.41, 5.0, 0.5),
        (0.12, 4.0, 0.7),
        (0.33, 1.0, 1.1),
        (0.36, 6.0, 0.6),
    ];
    for (across, delay, speed) in DROPS {
        let arch = (1.0 - across * across).powf(0.8);
        let start = shape.center.1 + shape.half_height * open * arch * 0.85 / 2.0;
        let length = ((app.loom_secs() - delay) * speed).clamp(0.0, 14.0);
        let x = (shape.center.0 + across * shape.half_width) as u16;
        for y in start as u16..(start + length) as u16 {
            if area.contains((x, y).into()) {
                put(buf, x, y, '|', BLOOD);
            }
        }
    }
}
