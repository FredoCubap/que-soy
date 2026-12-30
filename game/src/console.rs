//! La terminal bajo el ojo: alguien diagnostica su sistema mientras lo miran.
//! Es texto de `assets/text/terminal.txt`; aquí no se ejecuta ningún comando.

use ratatui::{buffer::Buffer, layout::Rect, style::Color};

use crate::{
    app::App,
    glitch,
    raw::{ERASE, Moment},
    script::{CONSOLE, ConsoleLine},
    view::{BRIGHT, GRAY, SCREEN, dim, put, put_str},
};

const PROMPT: &str = "yo@debian:~$ ";
const TWISTED: Color = Color::Rgb(230, 60, 55);
/// Pausas, en milisegundos: antes de teclear, antes de pulsar Enter y entre líneas de salida.
const THINK: u64 = 900;
const ENTER: u64 = 350;
const OUTPUT: u64 = 70;

/// Filas de la terminal cuando el ojo ya está fuera del todo.
pub fn rows(ground: Rect) -> u16 {
    (ground.height * 2 / 5).max(7)
}

/// Cada tecla tarda lo suyo, como cuando escribe una persona.
fn key_ms(line: usize, key: usize) -> u64 {
    50 + glitch::hash(line as u64, key as u64, 41) % 110
}

fn duration(index: usize, line: &ConsoleLine) -> u64 {
    if line.command {
        let keys: u64 = (0..line.text.chars().count())
            .map(|k| key_ms(index, k))
            .sum();
        THINK + keys + ENTER
    } else {
        OUTPUT
    }
}

/// Líneas ya visibles: índice y letras tecleadas.
fn visible(clock_ms: u64) -> Vec<(usize, usize)> {
    let total: u64 = CONSOLE
        .iter()
        .enumerate()
        .map(|(i, l)| duration(i, l))
        .sum();
    let mut left = clock_ms % total.max(1);
    let mut lines = Vec::new();
    for (index, line) in CONSOLE.iter().enumerate() {
        let needed = duration(index, line);
        let length = line.text.chars().count();
        if left >= needed {
            lines.push((index, length));
            left -= needed;
            continue;
        }
        if line.command {
            let mut typing = left.saturating_sub(THINK);
            let typed = (0..length)
                .take_while(|&k| {
                    let key = key_ms(index, k);
                    let done = typing >= key;
                    typing = typing.saturating_sub(key);
                    done
                })
                .count();
            lines.push((index, typed));
        }
        break;
    }
    lines
}

pub fn draw(buf: &mut Buffer, panel: Rect, app: &App) {
    let panel = panel.intersection(buf.area);
    if panel.height < 2 {
        return;
    }
    for at in panel.positions() {
        buf[at].reset();
    }
    let strain = app.strain();
    let border = dim(SCREEN, 0.45);
    put_str(
        buf,
        panel.x,
        panel.y,
        &"─".repeat(panel.width as usize),
        border,
    );
    put_str(
        buf,
        panel.x + 2,
        panel.y,
        " yo@debian: ~ ",
        dim(SCREEN, 0.8),
    );

    let mut lines = visible((app.typing_secs() * 1000.0) as u64);
    let room = panel.height as usize - 1;
    // Con `raw`, cada golpe se lleva una línea.
    if let Some(Moment::Kick(beat, _)) = app.raw() {
        let last = lines
            .len()
            .min(room)
            .saturating_sub(beat.saturating_sub(ERASE));
        lines.drain(..lines.len() - last);
    }
    let skip = lines.len().saturating_sub(room);
    let last = lines.len().saturating_sub(1);
    for (row, (position, &(index, typed))) in lines.iter().enumerate().skip(skip).enumerate() {
        let y = panel.y + 1 + row as u16;
        let line = &CONSOLE[index];
        let x = panel.x + 1;
        if line.command {
            put_str(buf, x, y, PROMPT, SCREEN);
            let text: String = line.text.chars().take(typed).collect();
            let start = x + PROMPT.len() as u16;
            put_str(buf, start, y, &text, BRIGHT);
            if position == last && (app.now.as_millis() / 500).is_multiple_of(2) {
                put(buf, start + typed as u16, y, '█', SCREEN);
            }
            continue;
        }
        // Cada línea aguanta la mirada hasta cierto punto; luego dice otra cosa.
        let limit = 0.15 + (glitch::hash(index as u64, 5, 43) % 45) as f32 / 100.0;
        match line.twisted {
            Some(twisted) if strain > limit => put_str(buf, x, y, twisted, TWISTED),
            _ => put_str(buf, x, y, line.text, GRAY),
        }
    }
    let level = match strain {
        s if s > 0.75 => 3,
        s if s > 0.4 => 2,
        s if s > 0.12 => 1,
        _ => 0,
    };
    glitch::corrupt(buf, panel, level, app.now, true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_types_letter_by_letter_and_starts_over() {
        assert_eq!(visible(0), [(0, 0)]);
        let first = CONSOLE[0].text.chars().count();
        let mut typed: Vec<_> = (0..duration(0, &CONSOLE[0]))
            .map(|ms| visible(ms)[0].1)
            .collect();
        typed.dedup();
        assert_eq!(typed, (0..=first).collect::<Vec<_>>());
        let total: u64 = CONSOLE
            .iter()
            .enumerate()
            .map(|(i, l)| duration(i, l))
            .sum();
        assert_eq!(visible(total - 1).len(), CONSOLE.len());
        assert_eq!(visible(total), visible(0));
    }
}
