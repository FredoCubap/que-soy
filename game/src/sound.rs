//! El sonido de `raw`, sintetizado aquí mismo, sin muestras ni temas de nadie.
//! Se reproduce con lo que ya trae el sistema; si no hay nada, el juego sigue en silencio.

use std::{
    f32::consts::TAU,
    fs, io,
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread::{self, JoinHandle},
};

use crate::raw::{BEAT, BEATS, DROP, END, EYE_CLOSES, FLOOD, LEAD_IN, TAIL};

const RATE: f32 = 44_100.0;
/// Volumen máximo de la mezcla. Bajo a propósito: el resto lo pone cada quien.
const PEAK: f32 = 0.55;
const PLAYERS: [(&str, &[&str]); 3] = [("pw-play", &[]), ("paplay", &[]), ("aplay", &["-q"])];

/// Prepara el tema en segundo plano y lo toca cuando se lo piden.
pub struct Sound {
    path: PathBuf,
    ready: Option<JoinHandle<io::Result<()>>>,
    playing: Option<Child>,
}

impl Sound {
    pub fn prepare() -> Self {
        let path = std::env::temp_dir().join(format!("que-soy-{}.wav", std::process::id()));
        let target = path.clone();
        let ready = Some(thread::spawn(move || fs::write(target, wav(&track()))));
        Self {
            path,
            ready,
            playing: None,
        }
    }

    /// Empieza o corta el tema según lo que pida el juego.
    pub fn follow(&mut self, wanted: bool) {
        if !wanted {
            self.stop();
        } else if self.playing.is_none() {
            if let Some(ready) = self.ready.take() {
                let _ = ready.join();
            }
            self.playing = PLAYERS.iter().find_map(|(player, args)| {
                Command::new(player)
                    .args(*args)
                    .arg(&self.path)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .ok()
            });
        }
    }

    fn stop(&mut self) {
        if let Some(mut child) = self.playing.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.stop();
        if let Some(ready) = self.ready.take() {
            let _ = ready.join();
        }
        let _ = fs::remove_file(&self.path);
    }
}

/// Ruido blanco repetible.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// Un kick: chasquido, caída de tono y una cola distorsionada que llena el tiempo entero.
fn kick(length: f32) -> Vec<f32> {
    let mut noise = Noise(0x1234_5678);
    let (mut phase, mut low) = (0.0_f32, 0.0_f32);
    (0..(length * RATE) as usize)
        .map(|i| {
            let t = i as f32 / RATE;
            let pitch = 49.0 + 420.0 * (-t / 0.011).exp() + 95.0 * (-t / 0.055).exp();
            phase += pitch / RATE;
            let body = (phase * TAU).sin() + 0.25 * (phase * TAU * 2.0).sin();
            // Dos pasos de saturación con un filtro en medio: de ahí sale el gruñido.
            let first = (body * (5.0 + 9.0 * (-t / 0.05).exp())).tanh();
            low += (first - low) * 0.32;
            let dirty = ((low * 3.2 + 0.18).tanh() - 0.18) * 0.9;
            let click = noise.next() * (-t / 0.0025).exp() * 0.7;
            let gate = ((length - t) / 0.03).clamp(0.0, 1.0) * (-t / 0.42).exp();
            (dirty + click) * gate
        })
        .collect()
}

/// Lo digital rompiéndose mientras se llena la pantalla: un fallo por línea, cada vez más
/// juntos y más fuertes, y al final un trozo de kick atascado.
fn glitches(mix: &mut [f32], noise: &mut Noise) {
    const COUNT: usize = 34;
    let cut = (FLOOD * RATE) as usize;
    for event in 0..COUNT {
        let along = event as f32 / COUNT as f32;
        let start = ((along * FLOOD + (noise.next() + 1.0) * 0.02) * RATE) as usize;
        let length = 0.03 + 0.05 * (noise.next() + 1.0);
        let pitch = 180.0 + 1500.0 * (noise.next() + 1.0);
        let volume = 0.12 + 0.4 * along;
        let kind = event * 7 % 5;
        // Muestreo pobre: el valor se queda congelado unas cuantas muestras.
        let hold = [6, 18, 40, 11, 27][kind];
        let mut held = 0.0;
        for i in 0..(length * RATE) as usize {
            let Some(sample) = mix[..cut].get_mut(start + i) else {
                break;
            };
            let t = i as f32 / RATE;
            if i % hold == 0 {
                let square = |pitch: f32| if (t * pitch).fract() < 0.5 { 1.0 } else { -1.0 };
                held = match kind {
                    // Pitido, ruido roto, disco rayado, caída y módem.
                    0 => square(pitch),
                    1 => noise.next(),
                    2 => square(pitch * 0.4) * square(31.0),
                    3 => square(pitch * 2.0 * (1.0 - t / length * 0.8)),
                    _ => square(pitch) * square(pitch * 1.41),
                };
                // Pocos bits.
                held = (held * 3.0).round() / 3.0;
            }
            let gate = ((length - t) / 0.002).clamp(0.0, 1.0);
            *sample += held * volume * gate;
        }
    }
    // El atasco: el mismo trozo de golpe, repetido cada vez más corto hasta el silencio.
    let hit = kick(BEAT);
    let (mut at, mut length) = (FLOOD - 0.75, 0.11_f32);
    while at < FLOOD - 0.01 {
        let start = (at * RATE) as usize;
        for (i, k) in hit.iter().take((length * RATE) as usize).enumerate() {
            let Some(sample) = mix[..cut].get_mut(start + i) else {
                break;
            };
            *sample += k * 0.55;
        }
        at += length;
        length = (length * 0.86).max(0.022);
    }
}

/// Mezcla completa, mono.
fn track() -> Vec<f32> {
    let mut mix = vec![0.0_f32; ((END + TAIL) * RATE) as usize];
    let at = |secs: f32| (secs * RATE) as usize;
    let mut noise = Noise(0x9E37_79B9);

    // La pantalla se llena: un zumbido que sube y se corta en seco.
    let (mut low, mut drone) = (0.0_f32, 0.0_f32);
    for (i, sample) in mix[..at(FLOOD)].iter_mut().enumerate() {
        let t = i as f32 / RATE / FLOOD;
        low += (noise.next() - low) * (0.01 + 0.25 * t * t * t);
        drone += (41.0 + 60.0 * t * t) / RATE;
        let cut = ((1.0 - t) * 400.0).min(1.0);
        *sample += (low * 0.9 + (drone * TAU).sin() * 0.25) * t * t * cut;
    }

    glitches(&mut mix, &mut noise);

    let hit = kick(BEAT);
    for beat in 0..BEATS {
        let start = at(DROP + beat as f32 * BEAT);
        for (sample, k) in mix[start..].iter_mut().zip(&hit) {
            *sample += k;
        }
        // Platillo a contratiempo.
        if (8..EYE_CLOSES).contains(&beat) {
            let start = at(DROP + (beat as f32 + 0.5) * BEAT);
            let mut before = 0.0;
            for i in 0..at(0.06) {
                let n = noise.next();
                mix[start + i] += (n - before) * 0.16 * (-(i as f32) / RATE / 0.016).exp();
                before = n;
            }
        }
    }

    // La melodía, a media velocidad del kick, agachándose en cada golpe.
    const NOTES: [i32; 16] = [0, 0, 7, 0, 8, 7, 3, 2, 0, 0, 7, 0, 10, 8, 7, 3];
    for step in LEAD_IN * 2..EYE_CLOSES * 2 {
        let note = NOTES[(step / 2) % NOTES.len()];
        let pitch = 174.61 * 2.0_f32.powf(note as f32 / 12.0);
        let start = DROP + step as f32 * BEAT / 2.0;
        let length = BEAT / 2.0;
        for i in 0..at(length) {
            let t = i as f32 / RATE;
            let saws: f32 = [0.993, 1.0, 1.008, 2.004]
                .iter()
                .map(|detune| ((start + t) * pitch * detune).fract() * 2.0 - 1.0)
                .sum();
            let gate = (t / 0.004).min(1.0) * ((length - t) / 0.02).clamp(0.0, 1.0);
            let duck = if step % 2 == 0 {
                0.35 + 0.65 * (t / length)
            } else {
                1.0
            };
            mix[at(start) + i] += (saws * 1.1).tanh() * 0.2 * gate * duck;
        }
    }

    // Al final, solo un pulso tranquilo que se va.
    for pulse in 0..3 {
        let start = at(END + 0.35 + pulse as f32 * 0.8);
        for i in 0..at(0.3) {
            let t = i as f32 / RATE;
            let soft = (TAU * 52.0 * t).sin() * (-t / 0.09).exp() * (t / 0.005).min(1.0);
            mix[start + i] += soft * (0.5 - 0.14 * pulse as f32);
        }
    }

    let loudest = mix.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
    mix.iter_mut().for_each(|s| *s *= PEAK / loudest);
    mix
}

/// WAV mono de 16 bits.
fn wav(samples: &[f32]) -> Vec<u8> {
    let (rate, size) = (RATE as u32, samples.len() as u32 * 2);
    let mut out = Vec::with_capacity(44 + size as usize);
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16_u32.to_le_bytes());
    out.extend(1_u16.to_le_bytes());
    out.extend(1_u16.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * 2).to_le_bytes());
    out.extend(2_u16.to_le_bytes());
    out.extend(16_u16.to_le_bytes());
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    out.extend(
        samples
            .iter()
            .flat_map(|s| ((s * i16::MAX as f32) as i16).to_le_bytes()),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_silence_is_silent_and_every_beat_hits() {
        let mix = track();
        let loud = |from: f32, to: f32| {
            let part = &mix[(from * RATE) as usize..(to * RATE) as usize];
            (part.iter().map(|s| s * s).sum::<f32>() / part.len() as f32).sqrt()
        };
        assert_eq!(loud(FLOOD + 0.01, DROP - 0.01), 0.0);
        // Los fallos crecen hasta el corte.
        assert!(loud(0.0, 1.0) > 0.01 && loud(2.0, 3.0) > loud(0.0, 1.0) * 1.5);
        for beat in 0..BEATS {
            let start = DROP + beat as f32 * BEAT;
            assert!(loud(start, start + 0.1) > 0.1, "golpe {beat}");
        }
        assert!(mix.iter().all(|s| s.abs() <= PEAK + 0.001));
        assert!(loud(END + 2.5, END + 2.9) < 0.02);
    }

    /// Para oírlo fuera del juego: cargo test -p game export_raw -- --ignored
    #[test]
    #[ignore]
    fn export_raw() {
        let path = std::env::temp_dir().join("que-soy-raw.wav");
        fs::write(&path, wav(&track())).unwrap();
        println!("{}", path.display());
    }
}
