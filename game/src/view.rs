//! Todo lo que se dibuja. El arte viene de `assets/ascii`, incrustado al compilar.

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
    widgets::{Block, Clear, Paragraph, Widget, Wrap},
};

use crate::{
    app::{App, Scene},
    glitch, night, raw,
    script::THOUGHTS,
    shell,
};

pub const MIN_WIDTH: u16 = 80;
pub const MIN_HEIGHT: u16 = 24;
const TEXT_ROWS: u16 = 7;

const FRIEND: &str = include_str!("../../assets/ascii/friend.txt");
const STREETS: [(u16, u16, &str); 3] = [
    (160, 40, include_str!("../../assets/ascii/street_160.txt")),
    (120, 30, include_str!("../../assets/ascii/street_120.txt")),
    (80, 20, include_str!("../../assets/ascii/street_80.txt")),
];

pub const GRAY: Color = Color::Rgb(125, 125, 125);
pub const BRIGHT: Color = Color::Rgb(215, 215, 215);
pub const SCREEN: Color = Color::Rgb(110, 190, 140);
pub const WARM: Color = Color::Rgb(255, 200, 120);

/// Vida de un pensamiento y tiempo entre sus letras.
const THOUGHT_MS: u64 = 3500;
const LETTER_MS: u64 = 33;

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let buf = frame.buffer_mut();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        let msg = format!(
            "La ventana es muy pequeña: {}x{}. Agrándala a {MIN_WIDTH}x{MIN_HEIGHT} o más. Q sale.",
            area.width, area.height
        );
        Paragraph::new(msg)
            .wrap(Wrap { trim: true })
            .render(area, buf);
        return;
    }
    match app.scene {
        Scene::Title => {
            night::draw(buf, area, app);
            return night::title(buf, area, app);
        }
        Scene::Room => room(buf, area, app),
        // Nada de texto mientras se gira: solo el silencio.
        Scene::Turning { .. } => {
            night::draw(buf, area, app);
            shell::draw_threads(buf, area, app);
            night::looming_eye(buf, area, app);
            shell::draw(buf, area, app);
        }
        Scene::Opening { .. } => opening(buf, area, app),
        Scene::Street => street(buf, area, area, app),
    }
    footer(buf, area, app);
}

/// Un tamaño de un dibujo: columnas, filas y texto.
pub type Size = (u16, u16, &'static str);

/// Dónde cae un dibujo en la terminal. Traduce coordenadas de su SVG a celdas.
pub struct Art {
    art: &'static str,
    svg: (f32, f32),
    left: i32,
    top: i32,
    width: u16,
    height: u16,
}

impl Art {
    /// Elige el tamaño más grande que cabe, apoyado en la fila `ground`.
    pub fn fit(sizes: &[Size], svg: (f32, f32), area: Rect, ground: u16) -> Self {
        let &(width, height, art) = sizes
            .iter()
            .rev()
            .find(|(w, h, _)| *w <= area.width && *h <= ground)
            .unwrap_or(&sizes[0]);
        Self {
            art,
            svg,
            left: (area.width - width) as i32 / 2,
            top: ground as i32 - height as i32,
            width,
            height,
        }
    }

    pub fn cell(&self, x: f32, y: f32) -> (u16, u16) {
        let col = self.left + (x / self.svg.0 * self.width as f32) as i32;
        let row = self.top + (y / self.svg.1 * self.height as f32) as i32;
        (col.max(0) as u16, row.max(0) as u16)
    }

    pub fn rect(&self, (x0, y0): (f32, f32), (x1, y1): (f32, f32)) -> Rect {
        let (left, top) = self.cell(x0, y0);
        let (right, bottom) = self.cell(x1, y1);
        Rect::new(left, top, right - left + 1, bottom - top + 1)
    }

    /// Como `cell`, pero sin redondear.
    pub fn point(&self, x: f32, y: f32) -> (f32, f32) {
        (
            self.left as f32 + x / self.svg.0 * self.width as f32,
            self.top as f32 + y / self.svg.1 * self.height as f32,
        )
    }

    pub fn width(&self) -> u16 {
        self.width
    }

    /// Recorre las celdas del dibujo que caen dentro de la terminal.
    pub fn each(&self, mut paint: impl FnMut(u16, u16, char)) {
        for (row, line) in self.art.lines().enumerate() {
            let y = self.top + row as i32;
            if y < 0 {
                continue;
            }
            let blank = std::iter::repeat(' ');
            for (col, ch) in line
                .chars()
                .chain(blank)
                .take(self.width as usize)
                .enumerate()
            {
                paint((self.left + col as i32) as u16, y as u16, ch);
            }
        }
    }
}

fn room(buf: &mut Buffer, area: Rect, app: &App) {
    let ground = area.height - night::TEXT_ROWS;
    let seconds = app.now.as_secs();
    let level = app.active_glitch();
    night::draw(buf, area, app);

    // En el nivel 3 los pensamientos y el ruido también invaden la zona del texto.
    let height = if level >= 3 { area.height - 1 } else { ground };
    let reach = Rect { height, ..area };
    // Con el ojo abierto, la ventana es lo único nítido en medio del ruido.
    let clear: Vec<_> = night::clear_area(area, app)
        .into_iter()
        .flat_map(|window| window.intersection(area).positions())
        .map(|at| (at, buf[at].clone()))
        .collect();
    thoughts(buf, reach, app, level);
    glitch::corrupt(buf, reach, level, app.now, app.soft);
    shell::draw_threads(buf, area, app);
    for (at, cell) in clear {
        buf[at] = cell;
    }
    night::looming_eye(buf, area, app);
    let picture = Rect {
        height: ground,
        ..area
    };
    raw::draw(buf, picture, app);
    raw::shake(buf, picture, app);
    if app.performing() {
        put_str(buf, 0, ground + 1, &options(app), BRIGHT);
        return;
    }

    put_str(buf, 0, ground, &format!(" {:<60}", message(app)), BRIGHT);
    // La historia también se ensucia, pero vuelve a estar limpia la mitad del tiempo.
    if level >= 2 && seconds % 8 >= 4 {
        let line = Rect::new(1, ground, 60, 1);
        glitch::corrupt(buf, line, level - 1, app.now, app.soft);
    }

    // Los golpes y las opciones van al final: el ruido nunca los tapa.
    if seconds % 6 < 2 {
        let door = night::door(area);
        let knock = " toc, toc ";
        let x = door.x + door.width / 2 - knock.len() as u16 / 2;
        put_str(buf, x, door.y.saturating_sub(1), knock, WARM);
        night::door_light(buf, area, WARM);
    }
    shell::draw(buf, area, app);
    put_str(buf, 0, ground + 1, &options(app), BRIGHT);
}

/// Mensaje en pantalla, escrito letra a letra.
fn message(app: &App) -> String {
    let text = match app.exchange() {
        Some(exchange) => format!("— {}", exchange.message),
        None if app.can_speak() => "— Aquí sigo.".to_string(),
        None => "(visto. no escribe más.)".to_string(),
    };
    let typed = app.now.saturating_sub(app.message_at).as_millis() as u64 / LETTER_MS;
    text.chars().take(typed as usize).collect()
}

fn options(app: &App) -> String {
    if app.shell.open {
        let what = match app.exchange() {
            Some(_) => "Escribe 1, 2 o la frase, y pulsa Enter",
            None => "Escribe y pulsa Enter",
        };
        return format!(" {what}   ·   «abrir» abre la puerta ");
    }
    let mut text = " [A] Abrir la puerta ".to_string();
    if app.performing() {
        return text;
    }
    if let Some(exchange) = app.exchange() {
        text += &format!("  [S] {} ", exchange.hide);
        if app.can_speak() {
            text += &format!("  [D] {} ", exchange.speak);
        }
    }
    text
}

fn thoughts(buf: &mut Buffer, area: Rect, app: &App, level: u8) {
    let base: usize = [0, 1, 4, 9][level as usize];
    let count = if app.soft {
        base.div_ceil(2)
    } else {
        base + app.kept.len().min(3) * usize::from(base > 0)
    };
    // En ventanas grandes caben más pensamientos sin que se sienta vacío.
    let count = count * (area.area() as usize / 1360).clamp(1, 3);
    let pool: Vec<_> = THOUGHTS.iter().filter(|t| t.level <= level).collect();
    for i in 0..count as u64 {
        // Cada pensamiento cambia a su propio ritmo.
        let clock = app.now.as_millis() as u64 + i * 700;
        let (turn, age) = (clock / THOUGHT_MS, clock % THOUGHT_MS);
        let h = glitch::hash(i, turn, 99);
        let text = pool[h as usize % pool.len()].text;
        let text: String = text.chars().take(area.width as usize / 2).collect();
        let width = text.chars().count() as u16;
        let x = area.x + 1 + (h >> 16) as u16 % (area.width - width - 2);
        let y = area.y + 1 + (h >> 36) as u16 % (area.height - 2);
        // Se escribe letra a letra y se borra igual antes de cambiar.
        let shown = (age.min(THOUGHT_MS - age) / LETTER_MS) as usize;
        let typed: String = text.chars().take(shown).collect();
        put_str(buf, x, y, &typed, Color::Rgb(165, 150, 110));
    }
}

/// La calle entra por la puerta y crece hasta cubrir toda la terminal.
fn opening(buf: &mut Buffer, area: Rect, app: &App) {
    night::draw(buf, area, app);
    let door = night::door(area);
    let t = app.opening_progress();
    let lerp = |a: u16, b: u16| (a as f32 + (b as f32 - a as f32) * t).round() as u16;
    let (left, top) = (lerp(door.left(), 0), lerp(door.top(), 0));
    let right = lerp(door.right(), area.right());
    let bottom = lerp(door.bottom(), area.bottom());
    let window = Rect::new(left, top, right - left, bottom - top);
    Clear.render(window, buf);
    street(buf, area, window, app);
    Block::bordered()
        .border_style(Style::new().fg(WARM))
        .render(window, buf);
}

/// Dibuja la calle completa, recortada a `window`.
fn street(buf: &mut Buffer, area: Rect, window: Rect, app: &App) {
    let ground = area.height - TEXT_ROWS;
    let (width, height, art) = STREETS
        .into_iter()
        .find(|(w, h, _)| *w <= area.width && *h <= ground + 3)
        .unwrap_or(STREETS[2]);
    let lines: Vec<Vec<char>> = art.lines().map(|l| l.chars().collect()).collect();
    let left = (area.width - width) / 2;
    // Si falta alto, se recorta cielo, nunca la calle.
    let top = ground as i32 - height as i32;

    for y in window.top()..window.bottom().min(ground) {
        let row = y as i32 - top;
        for x in window.left()..window.right() {
            if row < 0 {
                if glitch::hash(x as u64, y as u64, 5).is_multiple_of(90) {
                    put(buf, x, y, '.', GRAY);
                }
                continue;
            }
            // Fuera del dibujo se repite el borde, para llenar terminales anchas.
            let col = (x as i32 - left as i32).clamp(0, width as i32 - 1) as usize;
            let ch = lines
                .get(row as usize)
                .and_then(|l| l.get(col))
                .copied()
                .unwrap_or(' ');
            put(buf, x, y, ch, street_color(row as f32 / height as f32, ch));
        }
    }
    friend(buf, area.width / 2, ground, window, app);
    if app.scene == Scene::Street {
        put_str(
            buf,
            1,
            ground + 1,
            "Afuera hay más mundo del que cabía en la esquina.",
            BRIGHT,
        );
        put_str(buf, 1, ground + 2, "Con él aquí, no hay ruido.", WARM);
        put_str(buf, 1, ground + 4, "[R] Volver al cuarto", BRIGHT);
    }
}

fn street_color(depth: f32, ch: char) -> Color {
    match ch {
        '@' | '%' => Color::Rgb(255, 215, 130),
        _ if depth < 0.45 => Color::Rgb(205, 140, 110),
        _ if depth < 0.6 => Color::Rgb(150, 130, 160),
        _ => Color::Rgb(105, 135, 120),
    }
}

/// Es el único personaje sin ruido. Su cara nunca termina de formarse.
fn friend(buf: &mut Buffer, center: u16, ground: u16, window: Rect, app: &App) {
    const FEATURES: [char; 6] = [' ', '.', ' ', '-', '~', ' '];
    let left = center - 16;
    let top = ground - FRIEND.lines().count() as u16;
    let visible = |x: u16, y: u16| window.contains((x, y).into());
    for (row, line) in FRIEND.lines().enumerate() {
        let y = top + row as u16;
        let first = line.len() - line.trim_start().len();
        for (col, ch) in line.chars().enumerate().skip(first) {
            let x = left + col as u16;
            if visible(x, y) {
                put(buf, x, y, ch, WARM);
            }
        }
    }
    for (x, y) in [(5, 1), (7, 1), (5, 2), (6, 2), (7, 2)] {
        let turn = (app.now.as_millis() as u64 + x as u64 * 400) / 1800;
        let h = glitch::hash(x as u64, y as u64, turn);
        if visible(left + x, top + y) {
            put(
                buf,
                left + x,
                top + y,
                FEATURES[h as usize % FEATURES.len()],
                GRAY,
            );
        }
    }
}

fn footer(buf: &mut Buffer, area: Rect, app: &App) {
    let soft = if app.soft { "sí" } else { "no" };
    let noise = app
        .forced_glitch
        .map_or("auto".to_string(), |level| level.to_string());
    let mut text = format!(
        " 0-3 probar ruido: {noise}   G suave: {soft}   R reiniciar   Q salir   Tab terminal"
    );
    if app.shell.open {
        text = " Tab vuelve a la conversación   Ctrl+C sale".to_string();
    }
    let line = Rect::new(0, area.bottom() - 1, area.width, 1);
    Clear.render(line, buf);
    put_str(buf, 0, line.y, &text, Color::Rgb(100, 100, 100));
}

pub fn dim(color: Color, level: f32) -> Color {
    let level = level.clamp(0.0, 1.0);
    match color {
        Color::Rgb(r, g, b) => {
            let scale = |c: u8| (c as f32 * level) as u8;
            Color::Rgb(scale(r), scale(g), scale(b))
        }
        other => other,
    }
}

pub fn put(buf: &mut Buffer, x: u16, y: u16, ch: char, color: Color) {
    if let Some(cell) = buf.cell_mut((x, y)) {
        cell.set_char(ch).set_fg(color);
    }
}

pub fn put_str(buf: &mut Buffer, x: u16, y: u16, text: &str, color: Color) {
    for (i, ch) in text.chars().enumerate() {
        put(buf, x + i as u16, y, ch, color);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ratatui::{Terminal, backend::TestBackend};

    use super::*;
    use crate::{
        app::{Action, OPENING, TURNING},
        script::CONVERSATION,
    };

    fn screen(app: &App, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|f| draw(f, app)).unwrap();
        let buf = terminal.backend().buffer();
        let row = |y| (0..width).map(|x| buf[(x, y)].symbol()).collect::<String>() + "\n";
        (0..height).map(row).collect()
    }

    #[test]
    fn options_stay_readable_at_every_level() {
        for level in 0..=3 {
            for second in 0..40 {
                let mut app = App::in_room();
                app.apply(Action::SetGlitch(level));
                app.tick(Duration::from_secs(second));
                let text = screen(&app, 80, 24);
                assert!(text.contains("[A] Abrir la puerta"));
                assert!(text.contains(CONVERSATION[0].hide));
                assert!(text.contains(CONVERSATION[0].speak));
            }
        }
    }

    #[test]
    fn draws_at_any_size_without_panicking() {
        for (w, h) in [
            (1, 1),
            (79, 24),
            (80, 24),
            (81, 60),
            (120, 33),
            (160, 45),
            (300, 24),
            (400, 120),
        ] {
            let mut app = App::in_room();
            app.apply(Action::SetGlitch(3));
            screen(&app, w, h);
            app.apply(Action::OpenDoor);
            for step in 0..=40 {
                app.tick((TURNING + OPENING) * step / 40);
                screen(&app, w, h);
            }
        }
    }

    #[test]
    fn scene_fills_the_window() {
        for (w, h) in [(80, 24), (110, 30), (151, 34), (200, 50), (240, 57)] {
            let mut app = App::in_room();
            app.apply(Action::SetGlitch(0));
            app.tick(Duration::from_secs(20));
            let text = screen(&app, w, h);
            let used = text.lines().take((h - night::TEXT_ROWS) as usize);
            let right = used.map(|l| l.trim_end().chars().count()).max().unwrap();
            assert!(right >= w as usize * 85 / 100, "{w}x{h}: llega a {right}");
        }
    }

    #[test]
    fn starting_keeps_the_picture_in_place() {
        let mut app = App::new();
        app.tick(Duration::from_secs(16));
        let before = screen(&app, 151, 34);
        app.apply(Action::Start);
        app.apply(Action::SetGlitch(0));
        let after = screen(&app, 151, 34);
        let picture = |t: &str| t.lines().take(31).map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(picture(&before), picture(&after));
    }

    #[test]
    fn the_shell_shows_every_kept_phrase_at_any_size() {
        for (w, h) in [(80, 24), (151, 34), (300, 60)] {
            let mut app = App::in_room();
            app.apply(Action::ToggleShell);
            while app.exchange().is_some() {
                app.apply(Action::Hide);
            }
            "a".repeat(200)
                .chars()
                .for_each(|c| app.apply(Action::Type(c)));
            for second in 1..20 {
                app.tick(Duration::from_secs(second));
                let text = screen(&app, w, h);
                for exchange in CONVERSATION.iter() {
                    assert!(text.contains(exchange.speak), "{w}x{h}: {}", exchange.speak);
                }
            }
            app.apply(Action::ToggleShell);
            app.apply(Action::OpenDoor);
            for step in 0..60 {
                app.tick(app.now + Duration::from_millis(33) * step);
                screen(&app, w, h);
            }
        }
    }

    #[test]
    fn title_draws_at_any_size_and_invites_to_start() {
        for (w, h) in [(1, 1), (80, 24), (151, 34), (81, 90), (300, 24), (400, 120)] {
            let mut app = App::new();
            for half_second in 0..60 {
                app.tick(Duration::from_millis(half_second * 500));
                let text = screen(&app, w, h);
                assert!(w < MIN_WIDTH || text.contains("pulsa una tecla"));
            }
        }
    }

    #[test]
    fn the_whole_conversation_fits_in_80_columns() {
        for speak in [false, true] {
            let mut app = App::in_room();
            while let Some(exchange) = app.exchange() {
                app.tick(app.now + Duration::from_secs(9));
                app.tick(Duration::from_secs(app.now.as_secs() / 8 * 8));
                let text = screen(&app, 80, 24);
                assert!(text.contains(exchange.message), "{}", exchange.message);
                assert!(text.contains(exchange.hide), "{}", exchange.hide);
                assert_eq!(text.contains(exchange.speak), app.can_speak());
                app.apply(if speak { Action::Speak } else { Action::Hide });
            }
            assert_eq!(app.can_speak(), speak);
        }
    }

    #[test]
    fn the_noise_never_touches_the_open_eye() {
        for (w, h) in [(80, 24), (151, 34), (240, 57)] {
            let area = Rect::new(0, 0, w, h);
            let mut app = App::in_room();
            app.tick(Duration::from_secs(20));
            (0..4).for_each(|_| app.apply(Action::Hide));
            let mut compared = 0;
            // Antes de que salga de la ventana.
            for frame in 0..145 {
                app.tick(Duration::from_secs(20) + Duration::from_millis(33) * frame);
                let Some(eye) = night::clear_area(area, &app) else {
                    continue;
                };
                let mut quiet = Buffer::empty(area);
                night::draw(&mut quiet, area, &app);
                let mut noisy = Buffer::empty(area);
                room(&mut noisy, area, &app);
                for at in eye.positions() {
                    assert_eq!(quiet[at], noisy[at], "{w}x{h}, cuadro {frame}, {at}");
                    compared += 1;
                }
            }
            assert!(compared > 0, "{w}x{h}: el ojo nunca se abrió");
        }
    }

    /// Para mirar las escenas: cargo test -p game preview -- --ignored --nocapture
    #[test]
    #[ignore]
    fn preview() {
        let (w, h) = (151, 34);
        let mut title = App::new();
        for ms in [1200, 11000] {
            title.tick(Duration::from_millis(ms));
            println!("--- inicio {ms} ms\n{}", screen(&title, w, h));
        }
        println!("--- inicio chico\n{}", screen(&title, 80, 24));
        let mut app = App::in_room();
        for level in [1, 3] {
            app.apply(Action::SetGlitch(level));
            app.tick(Duration::from_millis(12500));
            println!("--- ruido {level}\n{}", screen(&app, w, h));
        }
        for (w, h) in [(151, 34), (80, 24)] {
            let mut app = App::in_room();
            (0..4).for_each(|_| app.apply(Action::Hide));
            app.tick(Duration::from_secs(20));
            for frame in 610..=1100 {
                app.tick(Duration::from_millis(33) * frame);
                if frame > 1000 {
                    app.point(0.2, 0.3);
                }
                if [740, 800, 960, 1100].contains(&frame) {
                    println!("--- ojo {frame}\n{}", screen(&app, w, h));
                }
            }
        }
        app.apply(Action::Restart);
        for _ in 0..=CONVERSATION.len() {
            app.tick(app.now + Duration::from_secs(4));
            let text = screen(&app, 80, 24);
            println!(
                "ruido {}\n{}",
                app.active_glitch(),
                text.lines().skip(21).collect::<Vec<_>>().join("\n")
            );
            app.apply(Action::Hide);
        }
        app.apply(Action::OpenDoor);
        let start = app.now;
        for ms in [500, 1100, 3500] {
            app.tick(start + Duration::from_millis(ms));
            println!("--- giro {ms} ms\n{}", screen(&app, w, h));
        }
        let start = start + TURNING;
        for step in [1, 2, 4] {
            app.tick(start + OPENING * step / 4);
            println!("--- apertura {step}/4\n{}", screen(&app, w, h));
        }
    }
}
