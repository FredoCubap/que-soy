//! Textos del juego. Se editan en `assets/text` y se incrustan al compilar.

use std::{collections::HashMap, sync::LazyLock};

use crate::shell::{Tone, normalize};

pub struct Thought {
    /// Ruido mínimo para que aparezca.
    pub level: u8,
    pub text: &'static str,
}

pub struct Exchange {
    pub message: &'static str,
    /// Respuesta que se calla lo que pasa.
    pub hide: &'static str,
    /// Respuesta que lo suelta.
    pub speak: &'static str,
}

pub struct ConsoleLine {
    /// Se teclea letra a letra, con el prompt delante.
    pub command: bool,
    pub text: &'static str,
    /// Lo que dice mientras el ojo se mueve.
    pub twisted: Option<&'static str>,
}

pub static CONSOLE: LazyLock<Vec<ConsoleLine>> = LazyLock::new(|| {
    // Aquí los espacios del principio importan: son las columnas de la salida.
    include_str!("../../assets/text/terminal.txt")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|line| match line.strip_prefix("$ ") {
            Some(command) => ConsoleLine {
                command: true,
                text: command.trim_end(),
                twisted: None,
            },
            None => {
                let (text, twisted) = match line.split_once(" => ") {
                    Some((text, twisted)) => (text, Some(twisted.trim_end())),
                    None => (line, None),
                };
                ConsoleLine {
                    command: false,
                    text: text.trim_end(),
                    twisted,
                }
            }
        })
        .collect()
});

/// Respuestas de la terminal lateral: lo que se escribe, ya normalizado, y lo que contesta.
pub static REPLIES: LazyLock<Vec<(String, &'static str)>> = LazyLock::new(|| {
    rows(include_str!("../../assets/text/shell.txt"))
        .filter_map(|line| line.split_once('|'))
        .flat_map(|(typed, reply)| typed.split(',').map(move |t| (normalize(t), reply.trim())))
        .collect()
});

type Voice = (Tone, &'static str);

type Voices = HashMap<String, Vec<Voice>>;

/// Lo que contesta la mente, por comando ya normalizado. La clave vacía guarda las frases que
/// sirven para cualquier cosa.
static MIND: LazyLock<Voices> = LazyLock::new(|| voices(|tone| tone != Tone::Calm));
/// Lo mismo, en la calma que deja `raw`.
static CALM: LazyLock<Voices> = LazyLock::new(|| voices(|tone| tone == Tone::Calm));

fn voices(wanted: impl Fn(Tone) -> bool) -> Voices {
    let mut voices = Voices::new();
    for line in rows(include_str!("../../assets/text/mind.txt")) {
        let mut parts = line.splitn(3, '|').map(str::trim);
        let (Some(typed), Some(mood), Some(text)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let Some(tone) = tone(mood).filter(|&tone| wanted(tone)) else {
            continue;
        };
        for command in typed.split(',') {
            voices
                .entry(normalize(command))
                .or_default()
                .push((tone, text));
        }
    }
    voices
}

fn tone(mood: &str) -> Option<Tone> {
    match mood {
        "ira" => Some(Tone::Anger),
        "tristeza" => Some(Tone::Sadness),
        "vacio" => Some(Tone::Emptiness),
        "caos" => Some(Tone::Chaos),
        "calma" => Some(Tone::Calm),
        _ => None,
    }
}

/// Respuesta a lo que sea: el comando exacto; si no, su comienzo, la palabra conocida más larga
/// que aparezca, la primera palabra y, si nada encaja, una frase suelta.
pub fn mind(typed: &str, turn: usize, calm: bool) -> Voice {
    let known = if calm { &*CALM } else { &*MIND };
    let words: Vec<_> = typed.split_whitespace().collect();
    let beginning = |n: usize| known.get(&words[..n].join(" "));
    let inside = || {
        let mut long: Vec<_> = words.iter().filter(|w| w.chars().count() >= 5).collect();
        long.sort_by_key(|w| std::cmp::Reverse(w.chars().count()));
        long.into_iter().find_map(|&w| known.get(w))
    };
    (2..=words.len())
        .rev()
        .find_map(beginning)
        .or_else(inside)
        .or_else(|| words.first().and_then(|&w| known.get(w)))
        .map_or_else(
            || stray_thought(turn, calm),
            |voices| voices[turn % voices.len()],
        )
}

/// Una frase suelta. Recorre todas antes de repetir alguna.
pub fn stray_thought(turn: usize, calm: bool) -> Voice {
    let voices = if calm { &CALM[""] } else { &MIND[""] };
    let gcd = |mut a: usize, mut b: usize| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    let step = (17..).find(|&s| gcd(s, voices.len()) == 1).unwrap_or(1);
    voices[turn * step % voices.len()]
}

pub static THOUGHTS: LazyLock<Vec<Thought>> = LazyLock::new(|| {
    rows(include_str!("../../assets/text/thoughts.txt"))
        .filter_map(|line| {
            let (level, text) = line.split_once('|')?;
            Some(Thought {
                level: level.trim().parse().ok()?,
                text: text.trim(),
            })
        })
        .collect()
});

pub static CONVERSATION: LazyLock<Vec<Exchange>> = LazyLock::new(|| {
    rows(include_str!("../../assets/text/conversation.txt"))
        .filter_map(|line| {
            let mut parts = line.split('|').map(str::trim);
            Some(Exchange {
                message: parts.next()?,
                hide: parts.next()?,
                speak: parts.next()?,
            })
        })
        .collect()
});

fn rows(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Si una línea está mal escrita, este test avisa en vez de que desaparezca en silencio.
    #[test]
    fn every_line_is_understood() {
        let thoughts = include_str!("../../assets/text/thoughts.txt");
        assert_eq!(
            rows(thoughts).count(),
            THOUGHTS.len(),
            "revisa thoughts.txt"
        );
        assert!(
            THOUGHTS.iter().all(|t| (1..=3).contains(&t.level)),
            "el nivel va de 1 a 3"
        );
        assert!(
            THOUGHTS.iter().any(|t| t.level == 1),
            "falta algún pensamiento de nivel 1"
        );
        let conversation = include_str!("../../assets/text/conversation.txt");
        assert_eq!(
            rows(conversation).count(),
            CONVERSATION.len(),
            "revisa conversation.txt"
        );
        let lines = include_str!("../../assets/text/mind.txt");
        for line in rows(lines) {
            let parts: Vec<_> = line.splitn(3, '|').map(str::trim).collect();
            assert!(
                parts.len() == 3 && !parts[2].is_empty(),
                "revisa mind.txt: {line}"
            );
            assert!(tone(parts[1]).is_some(), "ánimo desconocido: {line}");
            for command in parts[0].split(',').filter(|c| c.trim() != "*") {
                assert!(!normalize(command).is_empty(), "comando vacío: {line}");
            }
        }
        assert!(MIND.len() > 680, "solo {} comandos", MIND.len());
        let shell = include_str!("../../assets/text/shell.txt");
        assert!(rows(shell).all(|l| l.contains('|')), "revisa shell.txt");
        assert!(
            REPLIES
                .iter()
                .all(|(typed, reply)| !typed.is_empty() && !reply.is_empty())
        );
        for e in CONVERSATION.iter() {
            let phrase = normalize(e.speak);
            assert!(
                !phrase.is_empty() && e.speak.chars().count() <= 34,
                "{}",
                e.speak
            );
            assert!(
                REPLIES.iter().all(|(typed, _)| *typed != phrase),
                "repetida: {phrase}"
            );
        }
        assert!(
            CONSOLE[0].command,
            "terminal.txt debe empezar con un comando"
        );
        for line in CONSOLE.iter() {
            for text in [Some(line.text), line.twisted].into_iter().flatten() {
                assert!(text.chars().count() <= 76, "línea muy larga: {text}");
            }
        }
        for e in CONVERSATION.iter() {
            let width = e.hide.chars().count() + e.speak.chars().count();
            assert!(
                width <= 48,
                "respuestas muy largas: {} | {}",
                e.hide,
                e.speak
            );
        }
    }

    #[test]
    fn the_mind_answers_anything_without_repeating_itself() {
        assert!(MIND["ls"].contains(&mind("ls la home", 0, false)));
        assert!(MIND["git status"].contains(&mind("git status", 0, false)));
        assert!(MIND["git"].contains(&mind("git frobnicate", 0, false)));
        assert!(MIND["rabia"].contains(&mind("hoy tengo mucha rabia", 0, false)));
        assert!(MIND[""].contains(&mind("algo que nadie previó", 5, false)));
        assert_eq!(mind("rabia", 0, true).0, Tone::Calm);
        assert_eq!(mind("lo que sea", 3, true).0, Tone::Calm);
        let total = MIND[""].len();
        let mut seen: Vec<_> = (0..total)
            .map(|turn| stray_thought(turn, false).1)
            .collect();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), total);
    }
}
