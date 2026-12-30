//! La terminal lateral, donde se escribe lo que se calló. Cada hilo sale de la frase que lo ata.
//! No ejecuta nada: las respuestas están en `assets/text/shell.txt`.

use std::time::Duration;

use ratatui::{buffer::Buffer, layout::Rect, style::Color};

use crate::{
    app::App,
    glitch, night,
    script::{CONVERSATION, mind, stray_thought},
    view::{BRIGHT, GRAY, SCREEN, WARM, dim, put, put_str},
};

const PROMPT: &str = "$ ";
const MAX_INPUT: usize = 60;
const MAX_LOG: usize = 60;
/// Letras por segundo con que aparece la última respuesta.
const SPEECH: f32 = 45.0;
/// Lo que tarda en colarse un pensamiento que nadie pidió.
const INTRUSION_SECS: f32 = 1.6;
const TAUT: Color = Color::Rgb(230, 90, 80);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Typed,
    Reply,
    Warm,
    Anger,
    Sadness,
    Emptiness,
    Chaos,
    Calm,
}

#[derive(Default)]
pub struct Shell {
    pub open: bool,
    /// Cuánto se ha desplegado, de 0 a 1.
    shown: f32,
    pub input: String,
    log: Vec<(Tone, String)>,
    /// Segundos desde lo último que se dijo.
    age: f32,
    /// Respuestas dadas con el ojo fuera, para no repetirse.
    turn: usize,
    intrusion: Option<f32>,
}

impl Shell {
    pub fn toggle(&mut self) {
        self.open = !self.open;
        if self.open && self.log.is_empty() {
            self.say(Tone::Reply, "contesta abajo. «ayuda» si te pierdes.");
        }
    }

    /// Con el ojo fuera contesta la mente, a lo que sea. A veces añade algo que no viene al caso.
    pub fn wander(&mut self, typed: &str, now: Duration, calm: bool) {
        if self.turn == 0 {
            self.turn = 1 + now.as_millis() as usize % 997;
        }
        let (tone, text) = mind(typed, self.turn, calm);
        self.say(tone, text);
        self.turn += 1;
        // En la calma no se cuela nada.
        let intrudes = !calm && self.turn.is_multiple_of(3);
        self.intrusion = intrudes.then_some(INTRUSION_SECS);
    }

    pub fn tick(&mut self, elapsed: f32) {
        self.age += elapsed;
        if let Some(left) = self.intrusion {
            self.intrusion = Some(left - elapsed).filter(|left| *left > 0.0);
            if self.intrusion.is_none() {
                let (tone, text) = stray_thought(self.turn, false);
                self.say(tone, text);
                self.turn += 1;
            }
        }
        let step = if self.open { elapsed } else { -elapsed } * 4.0;
        self.shown = (self.shown + step).clamp(0.0, 1.0);
    }

    pub fn shown(&self) -> f32 {
        self.shown
    }

    pub fn type_char(&mut self, c: char) {
        if !c.is_control() && self.input.chars().count() < MAX_INPUT {
            self.input.push(c);
        }
    }

    pub fn say(&mut self, tone: Tone, text: impl Into<String>) {
        self.log.push((tone, text.into()));
        self.age = 0.0;
        if self.log.len() > MAX_LOG {
            self.log.remove(0);
        }
    }

    #[cfg(test)]
    pub fn last_tone(&self) -> Option<Tone> {
        self.log.last().map(|(tone, _)| *tone)
    }

    pub fn clear(&mut self) {
        self.log.clear();
    }
}

/// Para comparar lo que se escribe sin exigir mayúsculas, acentos ni signos.
pub fn normalize(text: &str) -> String {
    let plain: String = text
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Hay frases que no son parte del juego, las escriba quien las escriba.
pub fn is_serious(normalized: &str) -> bool {
    [
        "suicid",
        "matarme",
        "quiero morir",
        "quitarme la vida",
        "no quiero vivir",
        "seguir viviendo",
        "acabar con mi vida",
        "hacerme dano",
        "hacerme daño",
    ]
    .iter()
    .any(|phrase| normalized.contains(phrase))
}

/// Espacio que ocupa a la derecha, sin tocar las filas de texto.
pub fn panel(area: Rect, app: &App) -> Rect {
    let full = (area.width / 3).clamp(36, 52);
    let width = (full as f32 * app.shell.shown()).round() as u16;
    Rect::new(
        area.right() - width,
        area.y,
        width,
        area.height - night::TEXT_ROWS,
    )
}

/// Fila de la frase número `order` dentro del panel.
fn thread_row(panel: Rect, order: usize) -> u16 {
    panel.y + 2 + order as u16
}

pub fn draw(buf: &mut Buffer, area: Rect, app: &App) {
    let panel = panel(area, app);
    if panel.width < 3 {
        return;
    }
    for at in panel.positions() {
        buf[at].reset();
    }
    for y in panel.top()..panel.bottom() {
        put(buf, panel.x, y, '│', dim(SCREEN, 0.45));
    }
    let left = panel.x + 2;
    let width = panel.width as usize - 2;
    let clip = |text: &str| text.chars().take(width).collect::<String>();
    let write =
        |buf: &mut Buffer, y: u16, text: &str, color| put_str(buf, left, y, &clip(text), color);

    let title = match app.kept.len() {
        0 if app.answered == 0 => "sin hilos: no te has callado nada".to_string(),
        0 => "sin hilos".to_string(),
        1 => "1 hilo · escríbelo para soltarlo".to_string(),
        n => format!("{n} hilos · escríbelos para soltarlos"),
    };
    write(buf, panel.y, &title, dim(SCREEN, 0.8));
    // La terminal tapa la puerta, pero no a quien toca.
    if app.now.as_secs() % 6 < 2 {
        write(buf, panel.y + 1, "toc, toc", WARM);
    }
    let taut = !app.can_speak();
    for (order, &index) in app.kept.iter().enumerate() {
        let y = thread_row(panel, order);
        put(buf, panel.x, y, '├', if taut { TAUT } else { BRIGHT });
        write(
            buf,
            y,
            CONVERSATION[index].speak,
            if taut { TAUT } else { BRIGHT },
        );
    }

    // Abajo, lo que se escribe; encima, lo ya dicho.
    let input_row = panel.bottom() - 1;
    let room = width - PROMPT.len() - 1;
    let skip = app.shell.input.chars().count().saturating_sub(room);
    let visible: String = app.shell.input.chars().skip(skip).collect();
    write(buf, input_row, PROMPT, SCREEN);
    write(buf, input_row, &format!("{PROMPT}{visible}"), BRIGHT);
    put_str(buf, left, input_row, &clip(PROMPT), SCREEN);
    let cursor = left + (PROMPT.len() + visible.chars().count()) as u16;
    if (app.now.as_millis() / 500).is_multiple_of(2) && cursor < panel.right() {
        put(buf, cursor, input_row, '█', SCREEN);
    }
    // Justo encima, el mensaje que espera y las dos formas de contestarlo.
    let mut bottom = input_row;
    if let Some(exchange) = app.exchange() {
        bottom = input_row.saturating_sub(5);
        write(buf, bottom + 1, &format!("— {}", exchange.message), BRIGHT);
        write(buf, bottom + 2, &format!("  1  {}", exchange.hide), GRAY);
        let speak = match app.can_speak() {
            true => exchange.speak,
            false => "(no te sale)",
        };
        write(buf, bottom + 3, &format!("  2  {speak}"), GRAY);
    }
    let first = thread_row(panel, app.kept.len()) + 1;
    let lines: Vec<_> = app
        .shell
        .log
        .iter()
        .enumerate()
        .flat_map(|(order, (tone, text))| {
            // La última respuesta va apareciendo; lo que se tecleó ya estaba escrito.
            let mut left = match (order + 1 == app.shell.log.len(), tone) {
                (true, tone) if *tone != Tone::Typed => (app.shell.age * SPEECH) as usize,
                _ => usize::MAX,
            };
            wrap(text, width).into_iter().map(move |line| {
                let shown: String = line.chars().take(left).collect();
                left = left.saturating_sub(line.chars().count());
                (*tone, shown)
            })
        })
        .collect();
    let rows = bottom.saturating_sub(first) as usize;
    let skip = lines.len().saturating_sub(rows);
    let log = Rect::new(panel.x + 1, first, panel.width - 1, rows as u16);
    for (y, (tone, line)) in (first..).zip(&lines[skip..]) {
        let color = match tone {
            Tone::Typed => dim(BRIGHT, 0.75),
            Tone::Reply => GRAY,
            Tone::Warm => WARM,
            Tone::Anger => Color::Rgb(235, 75, 60),
            Tone::Sadness => Color::Rgb(115, 155, 220),
            Tone::Emptiness => Color::Rgb(115, 115, 115),
            Tone::Chaos => Color::Rgb(185, 200, 110),
            Tone::Calm => Color::Rgb(150, 215, 180),
        };
        write(buf, y, line, color);
    }
    // El ruido alcanza lo ya dicho, nunca las frases ni lo que estás escribiendo.
    glitch::corrupt(
        buf,
        log,
        app.active_glitch().saturating_sub(1),
        app.now,
        true,
    );
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split(' ') {
        let last = lines.last_mut().expect("siempre hay una línea");
        if !last.is_empty() && last.chars().count() + 1 + word.chars().count() > width {
            lines.push(word.to_string());
        } else {
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(word);
        }
    }
    lines
}

type Point = (f32, f32);

/// De dónde cuelga cada hilo (fracción del ancho) y dónde lo sujeta a él, en coordenadas del
/// SVG: primero colgado del techo; luego con la terminal abierta, más a la izquierda y abiertos.
const STRINGS: [(f32, Point, Point); 6] = [
    (0.30, (716.0, 520.0), (712.0, 226.0)),
    (0.52, (800.0, 24.0), (560.0, 250.0)),
    (0.88, (1030.0, 350.0), (640.0, 400.0)),
    (0.42, (770.0, 340.0), (735.0, 470.0)),
    (0.70, (930.0, 250.0), (600.0, 520.0)),
    (0.14, (650.0, 560.0), (760.0, 560.0)),
];
/// Lo que tarda en caer un hilo suelto.
pub const FALL: Duration = Duration::from_millis(1400);

pub fn draw_threads(buf: &mut Buffer, area: Rect, app: &App) {
    let panel = panel(area, app);
    let shown = app.shell.shown();
    let secs = app.now.as_secs_f32();
    let taut = !app.can_speak();
    for (order, &index) in app.kept.iter().enumerate() {
        let (top, hold, spread) = STRINGS[index % STRINGS.len()];
        // Con la terminal abierta, el hilo sale de su frase en vez del techo.
        let mix = |a: f32, b: f32| a + (b - a) * shown;
        let from = (
            mix(top * area.width as f32, panel.x as f32),
            mix(0.0, thread_row(panel, order) as f32),
        );
        let hold = (mix(hold.0, spread.0), mix(hold.1, spread.1));
        // Cuanto más se calla, más tirantes.
        let slack = mix(4.0, 2.0) / app.kept.len() as f32 + 0.4 * (secs * 0.8 + index as f32).sin();
        let color = if taut {
            TAUT
        } else {
            Color::Rgb(165, 155, 140)
        };
        let pulse = (secs * 0.3 + index as f32 * 0.37).fract();
        strand(
            buf,
            area,
            from,
            night::point(area, hold),
            slack,
            color,
            Some(pulse),
        );
    }
    for &(index, at) in &app.falling {
        let t = app.now.saturating_sub(at).as_secs_f32() / FALL.as_secs_f32();
        if t < 1.0 {
            let (top, hold, _) = STRINGS[index % STRINGS.len()];
            let drop = t * t * area.height as f32;
            let hold = night::point(area, hold);
            let from = (top * area.width as f32, drop);
            strand(buf, area, from, hold, drop * 0.6, dim(WARM, 1.0 - t), None);
        }
    }
}

/// Un hilo entre dos celdas, con su comba y una luz que lo recorre hacia él.
fn strand(
    buf: &mut Buffer,
    area: Rect,
    from: (f32, f32),
    to: (f32, f32),
    slack: f32,
    color: Color,
    pulse: Option<f32>,
) {
    let ground = area.height - night::TEXT_ROWS;
    let at = |t: f32| {
        let sag = slack * 4.0 * t * (1.0 - t);
        (
            from.0 + (to.0 - from.0) * t,
            from.1 + (to.1 - from.1) * t + sag,
        )
    };
    let steps = ((to.0 - from.0)
        .abs()
        .max((to.1 - from.1).abs() + slack * 2.0)
        * 1.5) as usize
        + 1;
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let (x, y) = at(t);
        let (nx, ny) = at(t + 0.01);
        if x < 0.0 || y < 0.0 || x >= area.width as f32 || y >= ground as f32 {
            continue;
        }
        let (dx, dy) = (nx - x, (ny - y) * 2.0);
        let ch = match () {
            _ if dx.abs() < dy.abs() * 0.4 => '|',
            _ if dy.abs() < dx.abs() * 0.4 => '-',
            _ if dx * dy > 0.0 => '\\',
            _ => '/',
        };
        // Un respiro a los lados, para que no se pierda en el dibujo.
        if ch != '-' {
            for side in [x as i32 - 1, x as i32 + 1] {
                if (0..area.width as i32).contains(&side) {
                    put(buf, side as u16, y as u16, ' ', color);
                }
            }
        }
        let lit = pulse.is_some_and(|p| (p - t).abs() < 0.02);
        put(
            buf,
            x as u16,
            y as u16,
            ch,
            if lit { BRIGHT } else { color },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_does_not_need_accents_or_signs() {
        assert_eq!(normalize("  SÍ, no puedo   dormir. "), "si no puedo dormir");
        assert_eq!(normalize("¿Qué soy?"), "que soy");
        assert_eq!(normalize("mañana"), "mañana");
        assert!(is_serious(&normalize("Me quiero morir")));
        assert!(is_serious(&normalize("ya no quiero vivir")));
        assert!(!is_serious(&normalize("Sí, no puedo dormir")));
    }

    #[test]
    fn long_replies_wrap_inside_the_panel() {
        let lines = wrap("uno dos tres cuatro", 8);
        assert_eq!(lines, ["uno dos", "tres", "cuatro"]);
    }
}
