//! Estado de la prueba: qué escena se ve y cuánto ruido hay. No dibuja nada.

use std::time::Duration;

use crate::{
    glitch,
    raw::{self, Moment},
    script::{CONVERSATION, Exchange, REPLIES},
    shell::{FALL, Shell, Tone, is_serious, normalize},
};

/// Pausa entre cuadros: 33 ms son unos 30 fps.
pub const FRAME: Duration = Duration::from_millis(33);

/// Con esto callado, ya no sale decir la verdad.
const TOO_MUCH: usize = 4;

/// Lo que dura la calma después de `raw`. La música apaga el ruido, no lo que se calló.
const CALM: Duration = Duration::from_secs(45);
/// Mientras se use, no se acaba: cada tecla asegura al menos esto. Y avisa antes de irse.
const CALM_KEPT: Duration = Duration::from_secs(25);
const CALM_WARNING: Duration = Duration::from_secs(10);
/// Lo que tarda en oírse el sonido desde que se pide: la imagen lo espera.
const SOUND_DELAY: Duration = Duration::from_millis(80);

/// Cuánto te sostiene la mirada el ojo después de cada tecla.
const STARE: Duration = Duration::from_millis(2500);

/// Quietud, sin teclas, que necesita el ojo para salir de la ventana.
const LOOM_AFTER: Duration = Duration::from_secs(5);
/// Quietud del cursor hasta que la pupila empieza a rasgarse.
const SLIT_AFTER: Duration = Duration::from_millis(1500);
/// Quietud del cursor hasta que el ojo mira por su cuenta, y cuánto dura cada mirada.
const WANDER_AFTER: Duration = Duration::from_secs(5);
const GLANCE_MS: u64 = 4000;
/// Cuánto mira lo que se escribe tras cada tecla, y cuánto se sobresalta tras cada Enter.
const READ_FOR: Duration = Duration::from_millis(1500);
const STARTLE_FOR: Duration = Duration::from_millis(500);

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
    /// Abre o cierra la terminal lateral.
    ToggleShell,
    Type(char),
    Erase,
    Submit,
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
    /// Cada elemento es el número del mensaje, y ata un hilo.
    pub kept: Vec<usize>,
    /// Hilos que se acaban de soltar y desde cuándo caen.
    pub falling: Vec<(usize, Duration)>,
    pub shell: Shell,
    raw_at: Option<Duration>,
    /// Ya terminaron los golpes y empezó la calma.
    landed: bool,
    calm_until: Duration,
    /// Última vez que el jugador hizo algo.
    pub touched_at: Duration,
    /// Párpado del ojo de la ventana, de 0 (cerrado) a 1.
    eye: f32,
    /// Cuánto ha salido el ojo de la ventana, de 0 a 1, y cuántos segundos lleva fuera.
    loom: f32,
    loom_secs: f32,
    /// Pupila: 0 redonda, 1 rasgada.
    slit: f32,
    /// Cuánto se retuerce la terminal, de 0 a 1: sube cuando el ojo se mueve o cambia la pupila.
    strain: f32,
    /// Tiempo que lleva tecleando quien escribe en la terminal.
    typing_secs: f32,
    /// Dónde está el cursor, si se ha movido, y hacia dónde mira ya el ojo.
    /// En fracciones de la ventana, de 0 a 1.
    pointer: Option<(f32, f32)>,
    look: Option<(f32, f32)>,
    pointed_at: Duration,
    /// Última tecla en la terminal lateral, y último Enter.
    typed_at: Option<Duration>,
    submitted_at: Option<Duration>,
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
            kept: Vec::new(),
            falling: Vec::new(),
            shell: Shell::default(),
            raw_at: None,
            landed: false,
            calm_until: Duration::ZERO,
            touched_at: Duration::ZERO,
            eye: 0.0,
            loom: 0.0,
            loom_secs: 0.0,
            slit: 0.0,
            strain: 0.0,
            typing_secs: 0.0,
            pointer: None,
            look: None,
            pointed_at: Duration::ZERO,
            typed_at: None,
            submitted_at: None,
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
        let elapsed = now.saturating_sub(self.now).as_secs_f32();
        self.move_eyelid(elapsed);
        self.move_eye(elapsed);
        self.shell.tick(elapsed);
        match self.raw() {
            Some(Moment::Tail) if !self.landed => self.land(),
            Some(Moment::Over) => self.raw_at = None,
            _ => {}
        }
        self.keep_calm(elapsed);
        self.falling
            .retain(|(_, at)| now.saturating_sub(*at) < FALL);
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
        // Mientras suena, solo queda la puerta o irse.
        let leaves = matches!(action, Action::OpenDoor | Action::Restart | Action::Quit);
        if self.performing() && !leaves && action != Action::ToggleSoft {
            return;
        }
        if self.calm() {
            self.calm_until = self.calm_until.max(self.now + CALM_KEPT);
        }
        // Usar la terminal lateral no ahuyenta al ojo: atrae su mirada.
        if self.shell.open || action == Action::ToggleShell {
            self.typed_at = Some(self.now);
        } else {
            self.touched_at = self.now;
        }
        match action {
            Action::Start if self.scene == Scene::Title => self.enter_room(),
            Action::OpenDoor if self.scene == Scene::Room => self.open_door(),
            Action::Hide if self.exchange().is_some() => {
                self.kept.push(self.answered);
                self.calm_until = Duration::ZERO;
                self.next_message();
            }
            Action::Speak if self.exchange().is_some() && self.can_speak() => {
                // Decir algo de verdad suelta también lo último que se calló.
                if let Some(&last) = self.kept.last() {
                    self.release(last);
                }
                self.next_message();
            }
            Action::SetGlitch(level) => self.forced_glitch = Some(level.min(3)),
            Action::ToggleSoft => self.soft = !self.soft,
            Action::ToggleShell if self.scene == Scene::Room => self.shell.toggle(),
            Action::Type(c) if self.shell.open => self.shell.type_char(c),
            Action::Erase if self.shell.open => {
                self.shell.input.pop();
            }
            Action::Submit if self.shell.open => self.submit(),
            Action::Restart => self.enter_room(),
            Action::Quit => self.quit = true,
            _ => {}
        }
    }

    /// El párpado se abre despacio y se cierra deprisa.
    fn move_eyelid(&mut self, elapsed: f32) {
        let target = match self.active_glitch() {
            _ if self.raw_at.is_some() => f32::from(self.eye_holds()),
            3 => 1.0,
            // Con ruido medio solo asoma un momento: puede que no hayas visto nada.
            2 if self.now.as_millis() % 9000 > 7600 => 0.3,
            _ => 0.0,
        };
        self.eye = if target > self.eye {
            (self.eye + elapsed * 0.35).min(target)
        } else {
            (self.eye - elapsed * 2.5).max(target)
        };
    }

    fn move_eye(&mut self, elapsed: f32) {
        let idle = self.now.saturating_sub(self.touched_at) > LOOM_AFTER;
        let out = match self.raw_at {
            Some(_) => self.eye_holds(),
            None => idle && self.active_glitch() == 3 && self.eye >= 1.0,
        };
        if out {
            self.loom = (self.loom + elapsed / 3.0).min(1.0);
            self.loom_secs += elapsed;
        } else {
            self.loom = (self.loom - elapsed * 1.6).max(0.0);
        }
        if self.loom == 0.0 {
            self.loom_secs = 0.0;
        }
        let quiet = self.now.saturating_sub(self.pointed_at);
        // Si el cursor no se mueve, el ojo mira por su cuenta: la terminal, la puerta, a ti.
        let wandering = self.loom >= 1.0 && (self.pointer.is_none() || quiet > WANDER_AFTER);
        let glance = glitch::hash(self.now.as_millis() as u64 / GLANCE_MS, 3, 47);
        let since = |at: Option<Duration>| at.map(|at| self.now.saturating_sub(at));
        let reading = self.loom > 0.0 && since(self.typed_at).is_some_and(|t| t < READ_FOR);
        let startled = since(self.submitted_at).is_some_and(|t| t < STARTLE_FOR);
        let target = if reading && quiet > STARTLE_FOR {
            // Mira lo que escribes, abajo a la derecha.
            Some((0.86, 0.92))
        } else if wandering {
            let part = |bits: u64| (bits % 100) as f32 / 100.0;
            Some((0.1 + 0.8 * part(glance), 0.15 + 0.8 * part(glance >> 20)))
        } else {
            self.pointer
        };

        let round = startled || quiet <= SLIT_AFTER || (wandering && glance >> 40 & 1 == 0);
        let slit = self.slit;
        let step = if round { -elapsed * 4.0 } else { elapsed * 0.6 };
        self.slit = (self.slit + step).clamp(0.0, 1.0);

        // La mirada persigue a su objetivo con un poco de retraso.
        let mut travel = 0.0;
        self.look = target.map(|target| {
            let from = self.look.unwrap_or(target);
            let ease = 1.0 - (-elapsed * 9.0).exp();
            let follow = |a: f32, b: f32| a + (b - a) * ease;
            let look = (follow(from.0, target.0), follow(from.1, target.1));
            travel = (look.0 - from.0).hypot(look.1 - from.1);
            look
        });

        if elapsed > 0.0 {
            let push = travel / elapsed * 1.5 + (self.slit - slit).abs() / elapsed;
            self.strain = (self.strain - elapsed * 0.6).max(push.min(1.0)).max(0.0);
        }
        if self.loom > 0.5 {
            // Con el ojo encima, los dedos dudan.
            self.typing_secs += elapsed * (1.0 - 0.7 * self.strain);
        }
    }

    /// El cursor se movió, en fracciones de la ventana. No cuenta como tecla: el ojo no
    /// retrocede.
    pub fn point(&mut self, x: f32, y: f32) {
        self.pointer = Some((x, y));
        self.pointed_at = self.now;
    }

    pub fn look(&self) -> Option<(f32, f32)> {
        self.look
    }

    pub fn strain(&self) -> f32 {
        match self.raw() {
            Some(Moment::Flood(t)) => t,
            Some(Moment::Kick(beat, _)) => 0.8 - 0.8 * beat as f32 / raw::EYE_CLOSES as f32,
            Some(_) => 0.0,
            None => self.strain,
        }
    }

    pub fn typing_secs(&self) -> f32 {
        self.typing_secs
    }

    pub fn slit(&self) -> f32 {
        self.slit
    }

    pub fn loom(&self) -> f32 {
        self.loom * self.loom * (3.0 - 2.0 * self.loom)
    }

    pub fn loom_secs(&self) -> f32 {
        self.loom_secs
    }

    /// Apertura del ojo ahora mismo, con un parpadeo lento cada tanto.
    pub fn eye_open(&self) -> f32 {
        if self.raw_at.is_some() {
            return self.eye;
        }
        let blink = (self.now.as_secs_f32() % 7.0 - 6.6).abs() / 0.35;
        self.eye * blink.min(1.0)
    }

    pub fn watching_player(&self) -> bool {
        self.now.saturating_sub(self.touched_at) < STARE
    }

    /// En qué momento de `raw` estamos, si está sonando.
    pub fn raw(&self) -> Option<Moment> {
        let secs = self
            .now
            .saturating_sub(self.raw_at? + SOUND_DELAY)
            .as_secs_f32();
        Some(raw::moment(secs))
    }

    /// Fuerza del último golpe, de 1 a 0.
    pub fn kick(&self) -> f32 {
        match self.raw() {
            Some(Moment::Kick(_, phase)) => (-phase * 5.0).exp(),
            _ => 0.0,
        }
    }

    /// Suena, y todavía no toca hacer nada más que oírlo.
    pub fn performing(&self) -> bool {
        self.raw()
            .is_some_and(|moment| !matches!(moment, Moment::Tail | Moment::Over))
    }

    pub fn calm(&self) -> bool {
        self.scene == Scene::Room && self.now < self.calm_until
    }

    /// Se acabaron los golpes: vuelve la terminal, y es el mejor momento para hablar.
    fn land(&mut self) {
        self.landed = true;
        self.calm_until = self.now + CALM;
        if !self.shell.open {
            self.shell.toggle();
        }
        self.shell.clear();
        self.shell.say(Tone::Calm, "ya.");
        let next = match (self.kept.is_empty(), self.exchange().is_some()) {
            (false, _) => {
                "no hay ruido. aprovecha: escribe una de las frases de arriba y suéltala."
            }
            (true, true) => "no hay ruido. ahora sí puedes contestar.",
            (true, false) => "no hay ruido ni hilos. queda la puerta: abrir",
        };
        self.shell.say(Tone::Calm, next);
    }

    /// Sin nada callado, la calma se queda. Con hilos, avisa antes de irse.
    fn keep_calm(&mut self, elapsed: f32) {
        if !self.calm() {
            return;
        }
        if self.kept.is_empty() {
            self.calm_until = self.now + CALM;
            return;
        }
        let left = self.calm_until - self.now;
        let before = left + Duration::from_secs_f32(elapsed);
        if left <= CALM_WARNING && before > CALM_WARNING {
            self.shell.say(
                Tone::Calm,
                "se está acabando. si no sueltas nada, el ruido vuelve.",
            );
        }
    }

    /// Cuando ya no queda nada por contestar ni por soltar, solo falta abrir.
    fn point_to_the_door(&mut self) {
        if self.kept.is_empty() && self.exchange().is_none() {
            self.shell.say(
                Tone::Calm,
                "ya está todo dicho. y siguen tocando. escribe: abrir",
            );
        }
    }

    fn eye_holds(&self) -> bool {
        match self.raw() {
            Some(Moment::Flood(_) | Moment::Silence) => true,
            Some(Moment::Kick(beat, _)) => beat < raw::EYE_CLOSES,
            _ => false,
        }
    }

    fn open_door(&mut self) {
        self.raw_at = None;
        self.scene = Scene::Turning { since: self.now };
        self.shell.open = false;
        // Nadie los corta: al abrir, simplemente se caen.
        for index in std::mem::take(&mut self.kept) {
            self.falling.push((index, self.now));
        }
    }

    fn release(&mut self, index: usize) {
        self.kept.retain(|&kept| kept != index);
        self.falling.push((index, self.now));
    }

    /// Lo que pasa al pulsar Enter en la terminal lateral. Nunca ejecuta nada de fuera.
    fn submit(&mut self) {
        let input = std::mem::take(&mut self.shell.input);
        let typed = normalize(&input);
        if typed.is_empty() {
            return;
        }
        self.submitted_at = Some(self.now);
        self.shell.say(Tone::Typed, format!("$ {}", input.trim()));
        let watched = self.loom > 0.5;
        if is_serious(&typed) {
            self.shell.say(
                Tone::Warm,
                "esto ya no es el juego. si va en serio, no te quedes solo: llama ahora a \
                 emergencias o a alguien de confianza.",
            );
            return;
        }
        let said = |&&index: &&usize| normalize(CONVERSATION[index].speak) == typed;
        if let Some(&index) = self.kept.iter().find(said) {
            self.release(index);
            let left = match self.kept.len() {
                0 => "lo dijiste. ya no hay hilos.".to_string(),
                1 => "lo dijiste. queda 1 hilo.".to_string(),
                n => format!("lo dijiste. quedan {n} hilos."),
            };
            self.shell.say(Tone::Warm, left);
            self.point_to_the_door();
            return;
        }
        if let Some(exchange) = self.exchange() {
            if typed == "1" || typed == normalize(exchange.hide) {
                self.apply(Action::Hide);
                self.shell
                    .say(Tone::Reply, "te callaste lo otro. eso ata un hilo.");
                return;
            }
            if typed == "2" || typed == normalize(exchange.speak) {
                if self.can_speak() {
                    self.apply(Action::Speak);
                    self.shell.say(Tone::Warm, "lo dijiste.");
                    self.point_to_the_door();
                } else {
                    self.shell
                        .say(Tone::Reply, "no te sale. suelta antes un hilo de arriba.");
                }
                return;
            }
        }
        if ["raw", "rawstyle", "hardstyle", "180"].contains(&typed.as_str()) {
            if watched || self.calm() {
                self.shell.open = false;
                self.landed = false;
                self.raw_at = Some(self.now);
            } else {
                self.shell.say(
                    Tone::Reply,
                    "todavía no. guárdalo para cuando no quepa nada más.",
                );
            }
            return;
        }
        match typed.as_str() {
            "help" | "exit" if watched || self.calm() => {
                self.shell.wander(&typed, self.now, self.calm());
            }
            "clear" if watched => self.shell.wander(&typed, self.now, false),
            "ayuda" | "help" => {
                for line in [
                    "contesta el mensaje con 1, con 2 o escribiendo la frase.",
                    "si te callas algo, queda arriba y ata un hilo. escríbelo para soltarlo.",
                    "también: abrir, limpiar, salir. y lo que se te ocurra.",
                ] {
                    self.shell.say(Tone::Reply, line);
                }
                if watched {
                    self.shell.say(
                        Tone::Chaos,
                        "y mientras te mire: cualquier comando. lo que sea.",
                    );
                    self.shell.say(Tone::Warm, "y si ya no cabe nada más: raw");
                }
            }
            "abrir" | "abrir la puerta" => self.open_door(),
            "limpiar" | "clear" => self.shell.clear(),
            "salir" | "exit" => self.shell.toggle(),
            _ if watched || self.calm() => {
                self.shell.wander(&typed, self.now, self.calm());
            }
            _ => match REPLIES.iter().find(|(known, _)| *known == typed) {
                Some((_, reply)) => self.shell.say(Tone::Reply, *reply),
                None => {
                    let hint = match (self.exchange(), self.kept.is_empty()) {
                        (Some(_), _) => "no te entendió. contesta 1 o 2.",
                        (None, false) => "escribe una de las frases de arriba.",
                        (None, true) => "no hay nada más que contestar. queda la puerta: abrir",
                    };
                    self.shell.say(Tone::Reply, hint);
                }
            },
        }
    }

    fn enter_room(&mut self) {
        self.scene = Scene::Room;
        self.answered = 0;
        self.kept.clear();
        self.falling.clear();
        self.shell = Shell::default();
        self.raw_at = None;
        self.calm_until = Duration::ZERO;
        self.message_at = self.now;
        self.forced_glitch = None;
        self.typing_secs = 0.0;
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
        self.kept.len() < TOO_MUCH || self.calm()
    }

    /// Ruido que se ve de verdad: cuando él aparece, no hay ninguno.
    pub fn active_glitch(&self) -> u8 {
        if self.scene != Scene::Room {
            return 0;
        }
        match self.raw() {
            Some(Moment::Flood(_)) => return 3,
            Some(Moment::Kick(beat, _)) => return 3_usize.saturating_sub(beat / 16) as u8,
            Some(_) => return 0,
            None if self.calm() => return 0,
            None => {}
        }
        self.forced_glitch.unwrap_or(match self.kept.len() {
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
    fn the_eye_opens_when_too_much_is_kept_and_closes_with_the_door() {
        let mut app = App::in_room();
        let mut frame = 0;
        let mut wait = |app: &mut App, seconds: u64| {
            let mut widest = 0.0_f32;
            for _ in 0..seconds * 30 {
                frame += 1;
                app.tick(FRAME * frame);
                widest = widest.max(app.eye_open());
            }
            widest
        };
        assert_eq!(wait(&mut app, 20), 0.0);
        app.apply(Action::Hide);
        app.apply(Action::Hide);
        let glimpse = wait(&mut app, 20);
        assert!(glimpse > 0.1 && glimpse <= 0.3, "{glimpse}");
        app.apply(Action::Hide);
        app.apply(Action::Hide);
        assert!(app.watching_player());
        assert_eq!(wait(&mut app, 10), 1.0);
        assert!(!app.watching_player());
        app.apply(Action::OpenDoor);
        wait(&mut app, 1);
        assert_eq!(app.eye_open(), 0.0);
    }

    #[test]
    fn the_eye_leaves_the_window_when_idle_and_follows_the_cursor() {
        let mut app = App::in_room();
        (0..TOO_MUCH).for_each(|_| app.apply(Action::Hide));
        let mut frame = 0;
        let mut wait = |app: &mut App, seconds: u32| {
            for _ in 0..seconds * 30 {
                frame += 1;
                app.tick(FRAME * frame);
            }
        };
        wait(&mut app, 4);
        assert_eq!(app.loom(), 0.0);
        wait(&mut app, 6);
        assert_eq!(app.loom(), 1.0);
        // Mover el cursor atrae la mirada, pero no lo ahuyenta.
        app.point(0.1, 0.2);
        wait(&mut app, 1);
        app.point(0.9, 0.8);
        wait(&mut app, 1);
        let (x, y) = app.look().unwrap();
        assert!((x - 0.9).abs() < 0.01 && (y - 0.8).abs() < 0.01, "{x},{y}");
        assert_eq!(app.loom(), 1.0);
        assert_eq!(app.slit(), 0.0);
        // Al moverse retuerce la terminal; quieto, la deja en paz aunque la pupila se rasgue.
        let calm = app.strain();
        app.point(0.1, 0.2);
        app.tick(app.now + FRAME);
        app.tick(app.now + FRAME);
        assert!(
            app.strain() > 0.9 && calm < 0.9,
            "{calm} -> {}",
            app.strain()
        );
        let typed = app.typing_secs();
        assert!(typed > 0.0);
        // Una tecla sí, y abrir la puerta también.
        app.apply(Action::ToggleSoft);
        wait(&mut app, 1);
        assert_eq!(app.loom(), 0.0);
        wait(&mut app, 9);
        app.apply(Action::OpenDoor);
        wait(&mut app, 1);
        assert_eq!(app.loom(), 0.0);
    }

    fn write(app: &mut App, text: &str) {
        text.chars().for_each(|c| app.apply(Action::Type(c)));
        app.apply(Action::Submit);
    }

    #[test]
    fn writing_what_was_kept_releases_its_thread_and_the_noise() {
        let mut app = App::in_room();
        (0..TOO_MUCH).for_each(|_| app.apply(Action::Hide));
        assert!(!app.can_speak());
        app.apply(Action::ToggleShell);
        write(&mut app, "no pasa nada");
        assert_eq!(app.kept, [0, 1, 2, 3]);
        write(&mut app, &CONVERSATION[1].speak.to_uppercase());
        assert_eq!(app.kept, [0, 2, 3]);
        assert_eq!(app.falling.len(), 1);
        // Vuelve a poder decir la verdad, y el ruido baja.
        assert!(app.can_speak());
        assert_eq!(app.active_glitch(), 2);
        for index in [0, 2, 3] {
            write(&mut app, CONVERSATION[index].speak);
        }
        assert!(app.kept.is_empty());
        assert_eq!(app.active_glitch(), 1);
    }

    #[test]
    fn typing_keeps_the_eye_out_and_makes_the_mind_answer() {
        let mut app = App::in_room();
        app.apply(Action::ToggleShell);
        let advance = |app: &mut App, seconds: u32| {
            (0..seconds * 30).for_each(|_| app.tick(app.now + FRAME));
        };
        // Sin el ojo, un comando cualquiera no tiene respuesta especial.
        write(&mut app, "uptime");
        assert_eq!(app.shell.last_tone(), Some(Tone::Reply));
        (0..TOO_MUCH).for_each(|_| write(&mut app, "1"));
        advance(&mut app, 12);
        assert_eq!(app.loom(), 1.0);
        for command in ["uptime", "sudo rm -rf /", "algo sin sentido"] {
            write(&mut app, command);
            let tone = app.shell.last_tone().unwrap();
            assert!(
                !matches!(tone, Tone::Typed | Tone::Reply | Tone::Warm),
                "{command}"
            );
            advance(&mut app, 1);
            assert_eq!(app.loom(), 1.0, "{command} ahuyentó al ojo");
        }
        let (x, y) = app.look().unwrap();
        assert!(x > 0.7 && y > 0.7, "mira a {x},{y}");
        // Lo serio nunca lo contesta la mente.
        write(&mut app, "me quiero morir");
        assert_eq!(app.shell.last_tone(), Some(Tone::Warm));
        // Soltar un hilo sí lo hace retroceder.
        write(&mut app, CONVERSATION[0].speak);
        advance(&mut app, 2);
        assert_eq!(app.loom(), 0.0);
    }

    #[test]
    fn raw_clears_the_noise_but_not_the_threads() {
        let mut app = App::in_room();
        app.apply(Action::ToggleShell);
        write(&mut app, "raw");
        assert_eq!(app.raw(), None);
        (0..TOO_MUCH).for_each(|_| write(&mut app, "1"));
        let advance = |app: &mut App, seconds: f32| {
            (0..(seconds * 30.0) as usize).for_each(|_| app.tick(app.now + FRAME));
        };
        advance(&mut app, 12.0);
        write(&mut app, "raw");
        assert!(matches!(app.raw(), Some(Moment::Flood(_))));
        // Mientras suena no se puede callar nada más.
        app.apply(Action::Hide);
        assert_eq!(app.kept.len(), TOO_MUCH);
        advance(&mut app, raw::DROP + 5.0);
        assert!(app.eye_open() == 1.0 && app.loom() == 1.0);
        advance(&mut app, 15.0);
        assert_eq!((app.eye_open(), app.loom()), (0.0, 0.0));
        // Al terminar los golpes ya se puede actuar, aunque quede la cola del sonido.
        advance(&mut app, 5.0);
        assert!(app.calm() && !app.performing() && app.shell.open);
        assert!(app.can_speak());
        write(&mut app, "uptime");
        assert_eq!(app.shell.last_tone(), Some(Tone::Calm));
        advance(&mut app, 5.0);
        assert_eq!((app.raw(), app.active_glitch()), (None, 0));
        assert_eq!(app.kept.len(), TOO_MUCH);
        app.apply(Action::ToggleShell);
        // La calma se acaba si no se suelta nada.
        advance(&mut app, 50.0);
        assert_eq!(app.active_glitch(), 3);
        // Y la puerta corta la música cuando sea.
        advance(&mut app, 12.0);
        app.apply(Action::ToggleShell);
        write(&mut app, "raw");
        app.apply(Action::OpenDoor);
        assert_eq!(app.raw(), None);
        assert!(matches!(app.scene, Scene::Turning { .. }));
    }

    #[test]
    fn calm_lasts_while_used_and_stays_when_everything_is_said() {
        let mut app = App::in_room();
        (0..TOO_MUCH).for_each(|_| app.apply(Action::Hide));
        app.land();
        let advance = |app: &mut App, seconds: u32| {
            (0..seconds * 30).for_each(|_| app.tick(app.now + FRAME));
        };
        for _ in 0..5 {
            advance(&mut app, 20);
            write(&mut app, "hola");
            assert!(app.calm());
        }
        // Con todo atado, ahora sí sale la verdad.
        write(&mut app, "2");
        assert_eq!(app.answered, TOO_MUCH + 1);
        for index in app.kept.clone() {
            write(&mut app, CONVERSATION[index].speak);
        }
        advance(&mut app, 300);
        assert!(app.calm() && app.active_glitch() == 0);
        // Callarse otra vez la rompe.
        app.apply(Action::ToggleShell);
        app.apply(Action::Hide);
        assert!(!app.calm());
    }

    #[test]
    fn the_message_can_be_answered_from_the_shell() {
        let mut app = App::in_room();
        app.apply(Action::ToggleShell);
        // Tal como lo escribiría cualquiera: sin acentos.
        write(&mut app, "si, todo bien");
        assert_eq!((app.answered, app.kept.as_slice()), (1, &[0][..]));
        write(&mut app, "si");
        assert_eq!(app.answered, 1);
        write(&mut app, "1");
        assert_eq!((app.answered, app.kept.as_slice()), (2, &[0, 1][..]));
        write(&mut app, "2");
        assert_eq!((app.answered, app.kept.as_slice()), (3, &[0][..]));
        // Con demasiado callado, decir la verdad no sale hasta soltar algo.
        let mut app = App::in_room();
        app.apply(Action::ToggleShell);
        (0..TOO_MUCH).for_each(|_| write(&mut app, "1"));
        write(&mut app, "2");
        assert_eq!(app.answered, TOO_MUCH);
        write(&mut app, CONVERSATION[0].speak);
        write(&mut app, "2");
        assert_eq!(app.answered, TOO_MUCH + 1);
    }

    #[test]
    fn the_shell_only_listens_when_open_and_can_open_the_door() {
        let mut app = App::in_room();
        write(&mut app, "abrir");
        assert_eq!(app.scene, Scene::Room);
        assert!(app.shell.input.is_empty());
        app.apply(Action::ToggleShell);
        app.apply(Action::Hide);
        write(&mut app, "abrir");
        assert!(matches!(app.scene, Scene::Turning { .. }));
        assert!(!app.shell.open && app.kept.is_empty());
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
