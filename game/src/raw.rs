//! `raw`: el momento en que un kick a 180 no deja sitio para nada más.
//! Aquí está el guion, que comparten la imagen y el sonido, y lo que se dibuja encima.

use ratatui::{buffer::Buffer, layout::Rect, style::Color};

use crate::{
    app::App,
    glitch,
    view::{BRIGHT, dim, put},
};

pub const BPM: f32 = 180.0;
pub const BEAT: f32 = 60.0 / BPM;
/// La pantalla se llena; luego, dos tiempos de silencio; luego entra el kick.
pub const FLOOD: f32 = 3.0;
pub const DROP: f32 = FLOOD + 2.0 * BEAT;
pub const BEATS: usize = 64;
/// En qué golpe entra la melodía, empieza a borrarse la terminal y se cierra el ojo.
pub const LEAD_IN: usize = 16;
pub const ERASE: usize = 32;
pub const EYE_CLOSES: usize = 48;
pub const END: f32 = DROP + BEATS as f32 * BEAT;
/// Lo que queda sonando después del último golpe.
pub const TAIL: f32 = 3.0;

const NOTHING: &str = "no hay nada ";
const WORTHLESS: &str = "n o   s i r v e s";
/// La última fila de «no hay nada» cae en este golpe.
const LAST_ROW: usize = 28;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Moment {
    /// Se llena, de 0 a 1.
    Flood(f32),
    Silence,
    /// Número de golpe y cuánto ha pasado de él, de 0 a 1.
    Kick(usize, f32),
    Tail,
    Over,
}

pub fn moment(secs: f32) -> Moment {
    match secs {
        s if s < FLOOD => Moment::Flood((s / FLOOD).max(0.0)),
        s if s < DROP => Moment::Silence,
        s if s < END => {
            let beat = (s - DROP) / BEAT;
            Moment::Kick(beat as usize, beat.fract())
        }
        s if s < END + TAIL => Moment::Tail,
        _ => Moment::Over,
    }
}

pub fn draw(buf: &mut Buffer, area: Rect, app: &App) {
    let Some(moment) = app.raw() else { return };
    let (shown, beat, phase) = match moment {
        Moment::Flood(t) => (t, None, 0.0),
        Moment::Silence => (1.0, None, 0.0),
        Moment::Kick(beat, phase) => (1.0, Some(beat), phase),
        Moment::Tail | Moment::Over => return,
    };
    let rows = area.height as usize;
    let letters: Vec<char> = NOTHING.chars().collect();
    // Las filas aparecen y caen salteadas, no de arriba abajo.
    let mut order: Vec<usize> = (0..rows).collect();
    order.sort_by_key(|&y| glitch::hash(y as u64, 61, 67));
    for (rank, &y) in order.iter().enumerate() {
        if rank as f32 / rows as f32 >= shown {
            break;
        }
        let falls = 1 + rank * LAST_ROW / rows;
        let offset = glitch::hash(y as u64, 71, 73) as usize % letters.len();
        let text = (0..area.width as usize).map(|x| letters[(x + offset) % letters.len()]);
        line(
            buf,
            area,
            (0, y as i32),
            text,
            dim(BRIGHT, 0.75),
            falls,
            beat,
            phase,
        );
    }
    // Esto lo dice el ojo. Es lo primero que se lleva el kick.
    if shown > 0.7 {
        let width = WORTHLESS.chars().count() as i32;
        let left = area.width as i32 / 2 - width / 2;
        let y = area.height as i32 / 2;
        if beat.is_none() {
            for x in left - 3..left + width + 3 {
                for y in y - 1..=y + 1 {
                    put(buf, x.max(0) as u16, y as u16, ' ', BRIGHT);
                }
            }
        }
        let red = Color::Rgb(245, 60, 50);
        line(buf, area, (left, y), WORTHLESS.chars(), red, 0, beat, phase);
    }
}

/// Una línea entera hasta su golpe; en él, sus letras caen y se apagan.
#[allow(clippy::too_many_arguments)]
fn line(
    buf: &mut Buffer,
    area: Rect,
    (left, y): (i32, i32),
    text: impl Iterator<Item = char>,
    color: Color,
    falls: usize,
    beat: Option<usize>,
    phase: f32,
) {
    let fall = match beat {
        Some(beat) if beat > falls => return,
        Some(beat) if beat == falls => phase,
        _ => 0.0,
    };
    for (i, ch) in text.enumerate().filter(|(_, ch)| *ch != ' ') {
        let weight = 3.0 + (glitch::hash(i as u64, y as u64, 79) % 10) as f32;
        let (x, y) = (left + i as i32, y + (fall * fall * weight) as i32);
        if (0..area.width as i32).contains(&x) && (0..area.height as i32).contains(&y) {
            put(buf, x as u16, y as u16, ch, dim(color, 1.0 - fall));
        }
    }
}

/// El golpe empuja la imagen a un lado y a otro. Es movimiento, no destello.
pub fn shake(buf: &mut Buffer, area: Rect, app: &App) {
    let Some(Moment::Kick(beat, _)) = app.raw() else {
        return;
    };
    let push = if beat < EYE_CLOSES { 2.6 } else { 1.4 };
    let by = if app.soft {
        0
    } else {
        (app.kick() * push) as usize
    };
    if by == 0 {
        return;
    }
    for y in area.top()..area.bottom() {
        let mut row: Vec<_> = (area.left()..area.right())
            .map(|x| buf[(x, y)].clone())
            .collect();
        if beat.is_multiple_of(2) {
            row.rotate_right(by)
        } else {
            row.rotate_left(by)
        }
        for (x, cell) in (area.left()..area.right()).zip(row) {
            buf[(x, y)] = cell;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_floods_goes_silent_and_then_kicks_64_times() {
        assert_eq!(moment(0.0), Moment::Flood(0.0));
        assert_eq!(moment(FLOOD + 0.01), Moment::Silence);
        let mut beats: Vec<_> = (0..40_000)
            .filter_map(|ms| match moment(ms as f32 / 1000.0) {
                Moment::Kick(beat, _) => Some(beat),
                _ => None,
            })
            .collect();
        beats.dedup();
        assert_eq!(beats, (0..BEATS).collect::<Vec<_>>());
        assert_eq!(moment(END + 0.1), Moment::Tail);
        assert_eq!(moment(END + TAIL + 0.1), Moment::Over);
    }
}
