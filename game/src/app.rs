//! Estado de la prueba: qué escena se ve y cuánto ruido hay. No dibuja nada.

use std::time::Duration;

use crate::script::{CONVERSATION, Exchange};

/// Pausa entre cuadros: 33 ms son unos 30 fps.
pub const FRAME: Duration = Duration::from_millis(33);

/// Con esto callado, ya no sale decir la verdad.
const TOO_MUCH: usize = 4;

/// Desde que se abre la puerta hasta que entra la calle: él se gira.
pub const TURNING: Duration = Duration::from_millis(3600);
/// Dentro del giro: cuándo deja la pantalla y cuándo ya mira a la puerta.
const LOOK_AWAY: Duration = Duration::from_millis(900);
const FACE_DOOR: Duration = Duration::from_millis(1400);

/// Cuánto tarda la pantalla en abrirse cuando se abre la puerta.
pub const OPENING: Duration = Duration::from_millis(2500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Title,
    Room,
    Turning { since: Duration },
    Opening { since: Duration },
    Street,
}

/// Hacia dónde mira él.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Screen,
    Back,
    Door,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Start,
    OpenDoor,
    /// Contestar callándose lo que pasa.
    Hide,
    /// Contestar de verdad.
    Speak,
    /// Fija el ruido a mano, para probar.
    SetGlitch(u8),
    ToggleSoft,
    Restart,
    Quit,
}

pub struct App {
    pub scene: Scene,
    /// Ruido fijado a mano. Sin él, manda lo que se calla.
    pub forced_glitch: Option<u8>,
    /// Glitch suave: menos cambios y más lentos.
    pub soft: bool,
    /// Mensajes ya contestados.
    pub answered: usize,
    /// Lo que se ha ido callando. El juego nunca muestra este número.
    pub kept: usize,
    /// Cuándo llegó el mensaje actual.
    pub message_at: Duration,
    /// Tiempo desde el arranque.
    pub now: Duration,
    pub quit: bool,
}

impl App {
    pub fn new() -> Self {
        Self {
            scene: Scene::Title,
            forced_glitch: None,
            soft: false,
            answered: 0,
            kept: 0,
            message_at: Duration::ZERO,
            now: Duration::ZERO,
            quit: false,
        }
    }

    #[cfg(test)]
    pub fn in_room() -> Self {
        Self {
            scene: Scene::Room,
            ..Self::new()
        }
    }

    pub fn tick(&mut self, now: Duration) {
        self.now = now;
        if let Scene::Turning { since } = self.scene
            && now.saturating_sub(since) >= TURNING
        {
            self.scene = Scene::Opening {
                since: since + TURNING,
            };
        }
        if let Scene::Opening { since } = self.scene
            && now.saturating_sub(since) >= OPENING
        {
            self.scene = Scene::Street;
        }
    }

    pub fn apply(&mut self, action: Action) {
        match action {
            Action::Start if self.scene == Scene::Title => self.enter_room(),
            Action::OpenDoor if self.scene == Scene::Room => {
                self.scene = Scene::Turning { since: self.now };
            }
            Action::Hide if self.exchange().is_some() => {
                self.kept += 1;
                self.next_message();
            }
            Action::Speak if self.exchange().is_some() && self.can_speak() => {
                self.kept = self.kept.saturating_sub(1);
                self.next_message();
            }
            Action::SetGlitch(level) => self.forced_glitch = Some(level.min(3)),
            Action::ToggleSoft => self.soft = !self.soft,
            Action::Restart => self.enter_room(),
            Action::Quit => self.quit = true,
            Action::Start | Action::OpenDoor | Action::Hide | Action::Speak => {}
        }
    }

    fn enter_room(&mut self) {
        self.scene = Scene::Room;
        self.answered = 0;
        self.kept = 0;
        self.message_at = self.now;
        self.forced_glitch = None;
    }

    fn next_message(&mut self) {
        self.answered += 1;
        self.message_at = self.now;
    }

    /// Mensaje que espera respuesta, si queda alguno.
    pub fn exchange(&self) -> Option<&'static Exchange> {
        if self.scene != Scene::Room {
            return None;
        }
        CONVERSATION.get(self.answered)
    }

    /// Soltar algo solo funciona a tiempo. La puerta, en cambio, siempre se puede abrir.
    pub fn can_speak(&self) -> bool {
        self.kept < TOO_MUCH
    }

    /// Ruido que se ve de verdad: cuando él aparece, no hay ninguno.
    pub fn active_glitch(&self) -> u8 {
        if self.scene != Scene::Room {
            return 0;
        }
        self.forced_glitch.unwrap_or(match self.kept {
            0 | 1 => 1,
            2 | 3 => 2,
            _ => 3,
        })
    }

    /// Cuándo se abrió la puerta, si ya se abrió. A partir de ahí nadie sigue escribiendo código.
    pub fn door_opened_at(&self) -> Option<Duration> {
        match self.scene {
            Scene::Title | Scene::Room => None,
            Scene::Turning { since } => Some(since),
            Scene::Opening { since } => Some(since.saturating_sub(TURNING)),
            Scene::Street => Some(Duration::ZERO),
        }
    }

    pub fn pose(&self) -> Pose {
        match self.door_opened_at().map(|at| self.now.saturating_sub(at)) {
            Some(elapsed) if elapsed >= FACE_DOOR => Pose::Door,
            Some(elapsed) if elapsed >= LOOK_AWAY => Pose::Back,
            _ => Pose::Screen,
        }
    }

    /// Cuánta luz de la puerta le llega, de 0 a 1.
    pub fn warmth(&self) -> f32 {
        let Some(at) = self.door_opened_at() else {
            return 0.0;
        };
        let lit = self.now.saturating_sub(at + LOOK_AWAY).as_secs_f32();
        (lit / (TURNING - LOOK_AWAY).as_secs_f32()).clamp(0.0, 1.0)
    }

    /// Avance de la apertura, de 0 a 1, con entrada y salida suaves.
    pub fn opening_progress(&self) -> f32 {
        match self.scene {
            Scene::Title | Scene::Room | Scene::Turning { .. } => 0.0,
            Scene::Street => 1.0,
            Scene::Opening { since } => {
                let t = self.now.saturating_sub(since).as_secs_f32() / OPENING.as_secs_f32();
                let t = t.clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn door_opens_and_reaches_the_street() {
        let mut app = App::in_room();
        app.apply(Action::OpenDoor);
        assert_eq!(app.active_glitch(), 0);
        app.tick(TURNING + OPENING / 2);
        assert!((app.opening_progress() - 0.5).abs() < 0.01);
        app.tick(TURNING + OPENING);
        assert_eq!(app.scene, Scene::Street);
        app.apply(Action::Hide);
        assert_eq!(app.answered, 0);
    }

    #[test]
    fn he_turns_before_the_street_comes_in() {
        let mut app = App::in_room();
        app.tick(Duration::from_secs(10));
        app.apply(Action::OpenDoor);
        let mut poses = vec![app.pose()];
        let mut warmth = app.warmth();
        for ms in (0..3600).step_by(33) {
            app.tick(Duration::from_millis(10_000 + ms));
            assert!(matches!(app.scene, Scene::Turning { .. }));
            assert!(app.warmth() >= warmth);
            warmth = app.warmth();
            poses.push(app.pose());
        }
        poses.dedup();
        assert_eq!(poses, [Pose::Screen, Pose::Back, Pose::Door]);
        app.tick(Duration::from_millis(13_600));
        assert!(matches!(app.scene, Scene::Opening { .. }));
        assert_eq!((app.pose(), app.warmth()), (Pose::Door, 1.0));
    }

    #[test]
    fn hiding_raises_the_noise_and_speaking_lowers_it() {
        let mut app = App::in_room();
        assert_eq!(app.active_glitch(), 1);
        app.apply(Action::Hide);
        app.apply(Action::Hide);
        assert_eq!(app.active_glitch(), 2);
        app.apply(Action::Speak);
        assert_eq!(app.active_glitch(), 1);
    }

    #[test]
    fn hiding_too_much_blocks_speaking_but_never_the_door() {
        let mut app = App::in_room();
        (0..TOO_MUCH).for_each(|_| app.apply(Action::Hide));
        assert_eq!(app.active_glitch(), 3);
        let answered = app.answered;
        app.apply(Action::Speak);
        assert_eq!(app.answered, answered);
        (0..50).for_each(|_| app.apply(Action::Hide));
        assert_eq!(app.answered, CONVERSATION.len());
        app.apply(Action::OpenDoor);
        assert!(matches!(app.scene, Scene::Turning { .. }));
    }
}
