//! La escena principal: la noche, él delante del monitor y la puerta a su espalda.

use ratatui::{buffer::Buffer, layout::Rect, style::Color};

use crate::{
    app::{App, Pose},
    eye, glitch, shell,
    view::{Art, BRIGHT, GRAY, SCREEN, Size, WARM, dim, put, put_str},
};

macro_rules! layer {
    ($name:literal: $($w:literal $h:literal),*) => {
        [$(($w, $h, include_str!(concat!("../../assets/ascii/", $name, "_", $w, ".txt")))),*]
    };
}
macro_rules! night {
    ($name:literal) => {
        layer!($name: 80 18, 90 20, 100 22, 110 24, 120 27, 130 29, 140 31, 150 33, 160 36, 170 38, 180 40, 190 42, 200 45, 210 47, 220 49, 230 51, 240 54)
    };
}
const SCENE: [Size; 17] = night!("night_scene");
const MAN: [Size; 17] = night!("night_man");
const MAN_BACK: [Size; 17] = night!("night_man_back");
const MAN_DOOR: [Size; 17] = night!("night_man_door");

const SVG: (f32, f32) = (1280.0, 576.0);
/// Filas de texto bajo el dibujo: historia, opciones y ayuda.
pub const TEXT_ROWS: u16 = 3;
/// Lo que tarda la luz en llegar del monitor a los rincones.
const REVEAL_SECS: f32 = 5.0;
/// Niveles de brillo distintos.
const LIGHT_STEPS: f32 = 24.0;
/// Cuándo aparece la luz bajo la puerta.
const DOOR_SECS: f32 = 6.0;
const CODE_LETTER_MS: usize = 70;

const CODE: [&str; 12] = [
    "fn vivir() {",
    "  let hoy = 1;",
    "  loop {",
    "    pensar();",
    "    // luego",
    "    seguir();",
    "  }",
    "}",
    "",
    "fn dormir() {",
    "  todo!()",
    "}",
];

fn fit(sizes: &[Size], area: Rect) -> Art {
    Art::fit(sizes, SVG, area, area.height - TEXT_ROWS)
}

pub fn clear_area(area: Rect, app: &App) -> Option<Rect> {
    eye::clear_area(&fit(&SCENE, area), app)
}

/// Una celda de la escena a partir de sus coordenadas en el SVG, sin redondear.
pub fn point(area: Rect, (x, y): (f32, f32)) -> (f32, f32) {
    fit(&SCENE, area).point(x, y)
}

pub fn looming_eye(buf: &mut Buffer, area: Rect, app: &App) {
    // La terminal lateral le quita sitio.
    let ground = Rect {
        height: area.height - TEXT_ROWS,
        width: area.width - shell::panel(area, app).width,
        ..area
    };
    eye::draw_looming(buf, &fit(&SCENE, area), ground, app);
}

pub fn door(area: Rect) -> Rect {
    fit(&SCENE, area).rect((1080.0, 24.0), (1239.0, 529.0))
}

pub fn draw(buf: &mut Buffer, area: Rect, app: &App) {
    let scene = fit(&SCENE, area);
    let pose = app.pose();
    let man = match pose {
        Pose::Screen => fit(&MAN, area),
        Pose::Back => fit(&MAN_BACK, area),
        Pose::Door => fit(&MAN_DOOR, area),
    };
    let secs = app.now.as_secs_f32();

    scene.each(|x, y, ch| put(buf, x, y, ch, GRAY));
    code(buf, &scene, app);
    smoke(buf, &scene, secs);
    eye::draw_in_window(buf, &scene, app);
    ghosts(buf, &man, app);
    man.each(|x, y, ch| {
        if ch != ' ' {
            let (ch, color) = man_cell(&man, pose, x, y, ch);
            put(buf, x, y, ch, color);
        }
    });
    let ground = area.height - TEXT_ROWS;
    light(
        buf,
        &scene,
        Rect {
            height: ground,
            ..area
        },
        secs,
    );

    // La luz de la puerta no depende del monitor: viene de afuera.
    let warmth = app.warmth();
    if app.door_opened_at().is_some() {
        door_glow(buf, &man, &scene, warmth);
        door_light(buf, area, WARM);
    } else if secs > DOOR_SECS {
        let glow = ((secs - DOOR_SECS) / 2.0).min(1.0) * (0.8 + 0.2 * (secs * 1.3).sin());
        door_light(buf, area, dim(WARM, glow));
    }
}

/// Con la puerta abierta, la luz cálida gana la cara, el hombro y el marco.
fn door_glow(buf: &mut Buffer, man: &Art, scene: &Art, warmth: f32) {
    let (face, neck) = man.cell(826.0, 262.0);
    let (shoulder, _) = man.cell(960.0, 0.0);
    man.each(|x, y, ch| {
        let strength = match () {
            _ if ch == ' ' => return,
            _ if y <= neck && x >= face && ch != ':' => warmth,
            _ if x >= shoulder => warmth * 0.6,
            _ => return,
        };
        let cell = &mut buf[(x, y)];
        cell.fg = mix(cell.fg, WARM, strength);
    });
    let door = scene.rect((1072.0, 16.0), (1246.0, 529.0));
    for y in door.top()..door.bottom() {
        for x in door.left()..door.right() {
            let cell = &mut buf[(x, y)];
            cell.fg = mix(cell.fg, WARM, warmth * 0.5);
        }
    }
}

/// Línea de luz bajo la puerta, en el tramo que la silla no tapa.
pub fn door_light(buf: &mut Buffer, area: Rect, color: Color) {
    let gap = fit(&SCENE, area).rect((1146.0, 24.0), (1239.0, 530.0));
    let line = "_".repeat(gap.width as usize);
    put_str(buf, gap.x, gap.bottom() - 1, &line, color);
}

pub fn title(buf: &mut Buffer, area: Rect, app: &App) {
    let y = area.height - TEXT_ROWS + 1;
    put_str(buf, 2, y, "¿ Q U É   S O Y ?", BRIGHT);
    let hint = "pulsa una tecla   ·   Q sale";
    let pulse = 0.65 + 0.35 * (app.now.as_secs_f32() * 2.0).sin();
    let x = area.width - hint.chars().count() as u16 - 2;
    put_str(buf, x, y, hint, dim(BRIGHT, pulse));
}

/// Con ruido, él se desfasa de sí mismo: copias en rojo y cian que asoman por los bordes.
fn ghosts(buf: &mut Buffer, man: &Art, app: &App) {
    const RED: Color = Color::Rgb(170, 45, 55);
    const CYAN: Color = Color::Rgb(45, 150, 160);
    let level = app.active_glitch();
    if level < 2 {
        return;
    }
    // Se separa y se junta despacio, sin destellos.
    let drift = (app.now.as_secs_f32() * 0.9).sin();
    let gap = if level == 2 {
        1
    } else {
        2 + drift.round() as i32
    };
    let mut copy = |shift: i32, color: Color| {
        man.each(|x, y, ch| {
            let x = x as i32 + shift;
            if ch != ' ' && x >= 0 {
                put(buf, x as u16, y, ch, color);
            }
        });
    };
    if level >= 3 {
        copy(gap * 3, dim(CYAN, 0.5));
    }
    copy(gap, CYAN);
    copy(-gap, RED);
}

fn man_cell(man: &Art, pose: Pose, x: u16, y: u16, ch: char) -> (char, Color) {
    const CURLS: [char; 6] = ['(', ')', '@', '&', 'S', 'c'];
    let (_, hair_end) = man.cell(0.0, 190.0);
    let (face_end, neck) = man.cell(790.0, 262.0);
    let (chair, _) = man.cell(1056.0, 0.0);
    if ch == ':' && y < hair_end {
        let h = glitch::hash(x as u64, y as u64, 23);
        (CURLS[h as usize % CURLS.len()], Color::Rgb(95, 85, 85))
    } else if pose == Pose::Screen && y <= neck && x < face_end {
        // El monitor le ilumina la cara.
        (ch, Color::Rgb(165, 215, 185))
    } else if x > chair {
        (ch, Color::Rgb(140, 100, 75))
    } else {
        (ch, Color::Rgb(175, 180, 180))
    }
}

/// Código que se escribe solo. Al terminar espera un poco y vuelve a empezar.
fn code(buf: &mut Buffer, scene: &Art, app: &App) {
    let screen = scene.rect((335.0, 200.0), (512.0, 322.0));
    let total: usize = CODE.iter().map(|l| l.chars().count() + 1).sum();
    // Al abrirse la puerta, el código se queda donde estaba.
    let clock = app.door_opened_at().unwrap_or(app.now);
    let typed = clock.as_millis() as usize / CODE_LETTER_MS % (total + 60);
    let mut left = typed.min(total);
    let mut lines: Vec<String> = Vec::new();
    for line in CODE {
        let len = line.chars().count() + 1;
        if left < len {
            lines.push(line.chars().take(left).chain(['_']).collect());
            break;
        }
        lines.push(line.to_string());
        left -= len;
    }
    // Se ven las últimas líneas, como en una terminal con scroll.
    let skip = lines.len().saturating_sub(screen.height as usize);
    for (y, line) in (screen.top()..).zip(&lines[skip..]) {
        let line: String = line.chars().take(screen.width as usize).collect();
        put_str(buf, screen.x, y, &line, SCREEN);
    }
}

/// El humo sube desde el cenicero; a ratos casi forma una palabra.
fn smoke(buf: &mut Buffer, scene: &Art, secs: f32) {
    let (x, bottom) = scene.cell(285.0, 440.0);
    let (_, top) = scene.cell(0.0, 215.0);
    let height = (bottom - top).max(1) as f32;
    // Se mece menos en ventanas chicas, para no tapar el código.
    let reach = scene.width() as f32 / 140.0 * 2.0;
    let sway = |up: f32| (up * 0.9 - secs * 1.6).sin() * (0.4 + up / height * reach);
    for y in top..=bottom {
        let up = (bottom - y) as f32;
        let ch = match (up / height * 4.0) as u8 {
            0 | 1 => {
                if sway(up + 0.5) > sway(up) {
                    ')'
                } else {
                    '('
                }
            }
            2 => '~',
            _ => '.',
        };
        let fade = 1.0 - 0.6 * up / height;
        put(
            buf,
            (x as f32 + sway(up)).round() as u16,
            y,
            ch,
            dim(BRIGHT, fade),
        );
    }
    let cycle = secs % 14.0;
    if (9.0..13.0).contains(&cycle) {
        let strength = ((cycle - 9.0) * std::f32::consts::PI / 4.0).sin() * 0.8;
        // Las letras van dentro de la columna de humo, de arriba abajo.
        let first = top + (bottom - top) / 4;
        for (y, ch) in (first..).zip("abre".chars()) {
            let x = (x as f32 + sway((bottom - y) as f32)).round() as u16;
            put(buf, x, y, ch, dim(WARM, strength));
        }
    }
}

/// Todo se ve por la luz del monitor: se extiende desde él y luego respira despacio.
fn light(buf: &mut Buffer, scene: &Art, area: Rect, secs: f32) {
    let (cx, cy) = scene.cell(390.0, 270.0);
    let reach = secs / REVEAL_SECS * area.width as f32;
    let breath = 0.92 + 0.08 * (secs * 1.1).sin();
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let dx = x as f32 - cx as f32;
            let dy = (y as f32 - cy as f32) * 2.0;
            let distance = dx.hypot(dy);
            let arrived = ((reach - distance) / 12.0).clamp(0.0, 1.0);
            let falloff = (1.0 - distance / area.width as f32 * 0.6).max(0.45);
            let cell = &mut buf[(x, y)];
            // En pasos: si cada celda cambiara en cada cuadro, la terminal tendría que redibujar todo.
            let level = (arrived * falloff * breath * LIGHT_STEPS).round() / LIGHT_STEPS;
            if level < 0.05 {
                cell.set_char(' ');
            }
            cell.fg = dim(cell.fg, level);
        }
    }
}

fn mix(from: Color, to: Color, amount: f32) -> Color {
    let (Color::Rgb(r0, g0, b0), Color::Rgb(r1, g1, b1)) = (from, to) else {
        return from;
    };
    let lerp = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * amount) as u8;
    Color::Rgb(lerp(r0, r1), lerp(g0, g1), lerp(b0, b1))
}
