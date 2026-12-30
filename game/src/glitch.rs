//! Ruido sobre celdas ya dibujadas. Es determinista: mismo instante, mismo resultado.

use std::time::Duration;

use ratatui::{buffer::Buffer, layout::Rect, style::Color};

const ASCII: &[char] = &['/', '\\', '?', '%', '#', '&', ':', ';', '~', '!'];
const ALIEN: &[char] = &['█', '▓', '▒', '░', '¤', '§', '¿', 'Ø', '╬', '┤'];

/// Cada celda cambia como mucho unas 2 veces por segundo, para evitar destellos (fotosensibilidad).
const STEP: Duration = Duration::from_millis(500);
const SOFT_STEP: Duration = Duration::from_millis(1500);

pub fn hash(a: u64, b: u64, c: u64) -> u64 {
    let mut h = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.rotate_left(21) ^ c.rotate_left(42);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// Turno de una celda o fila. Cada una tiene su desfase: el ruido fluye en vez de saltar
/// todo a la vez, pero ninguna cambia más seguido que `STEP`.
fn turn(now: Duration, soft: bool, seed: u64) -> u64 {
    let step = if soft { SOFT_STEP } else { STEP }.as_millis() as u64;
    (now.as_millis() as u64 + seed % step) / step
}

/// Descompone el área: desplaza filas y cambia caracteres según el nivel (0 a 3).
pub fn corrupt(buf: &mut Buffer, area: Rect, level: u8, now: Duration, soft: bool) {
    let area = area.intersection(buf.area);
    // Por cada mil: celdas cambiadas y filas desplazadas.
    let (mut cells, mut rows, reach) = match level {
        0 => return,
        1 => (6, 0, 0),
        2 => (45, 120, 2),
        _ => (170, 400, 7),
    };
    if soft {
        cells /= 3;
        rows /= 3;
    }
    for y in area.top()..area.bottom() {
        let h = hash(y as u64, turn(now, soft, hash(y as u64, 11, 13)), 7);
        if h % 1000 < rows {
            shift_row(
                buf,
                area,
                y,
                1 + (h >> 16) as usize % reach,
                h >> 40 & 1 == 0,
            );
        }
        for x in area.left()..area.right() {
            let phase = hash(x as u64, y as u64, 17);
            let h = hash(x as u64, y as u64, turn(now, soft, phase));
            if h % 1000 >= cells {
                continue;
            }
            let alien = match level {
                1 => false,
                2 => h >> 20 & 3 == 0,
                _ => h >> 20 & 3 != 0,
            };
            let set = if alien { ALIEN } else { ASCII };
            let cell = &mut buf[(x, y)];
            cell.set_char(set[(h >> 24) as usize % set.len()]);
            cell.set_fg(if alien {
                Color::Rgb(150, 50, 60)
            } else {
                Color::Rgb(120, 120, 120)
            });
        }
    }
}

fn shift_row(buf: &mut Buffer, area: Rect, y: u16, by: usize, right: bool) {
    let mut row: Vec<_> = (area.left()..area.right())
        .map(|x| buf[(x, y)].clone())
        .collect();
    if row.is_empty() {
        return;
    }
    let by = by % row.len();
    if right {
        row.rotate_right(by)
    } else {
        row.rotate_left(by)
    }
    for (x, cell) in (area.left()..area.right()).zip(row) {
        buf[(x, y)] = cell;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changed(level: u8, soft: bool) -> usize {
        let area = Rect::new(0, 0, 80, 24);
        let clean = Buffer::empty(area);
        let mut buf = clean.clone();
        corrupt(&mut buf, area, level, Duration::from_millis(1500), soft);
        clean.diff(&buf).len()
    }

    #[test]
    fn each_level_is_noisier_and_soft_is_calmer() {
        assert_eq!(changed(0, false), 0);
        assert!(changed(1, false) > 0);
        assert!(changed(1, false) < changed(2, false));
        assert!(changed(2, false) < changed(3, false));
        assert!(changed(3, true) < changed(3, false));
    }

    #[test]
    fn each_cell_changes_at_most_twice_per_second() {
        for seed in 0..500 {
            let turns: Vec<_> = (0..5000)
                .map(|ms| turn(Duration::from_millis(ms), false, seed))
                .collect();
            let changes: Vec<_> = (1..5000).filter(|&i| turns[i] != turns[i - 1]).collect();
            assert!(changes.windows(2).all(|w| w[1] - w[0] >= 500));
        }
    }

    #[test]
    fn noise_flows_instead_of_jumping() {
        let area = Rect::new(0, 0, 80, 24);
        let at = |ms| {
            let mut buf = Buffer::empty(area);
            corrupt(&mut buf, area, 3, Duration::from_millis(ms), false);
            buf
        };
        for frame in 0..60 {
            let changed = at(frame * 33).diff(&at((frame + 1) * 33)).len();
            assert!(
                changed > 0 && changed < 80 * 24 / 10,
                "cambiaron {changed} celdas"
            );
        }
    }
}
