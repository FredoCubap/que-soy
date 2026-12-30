//! Textos del juego. Se editan en `assets/text` y se incrustan al compilar.

use std::sync::LazyLock;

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
}
