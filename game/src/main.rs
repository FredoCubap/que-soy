//! Prueba jugable: una habitación de noche, una conversación y una puerta que abre la pantalla.

mod app;
mod glitch;
mod night;
mod script;
mod view;

use std::{io, time::Instant};

use app::{Action, App, FRAME, Scene};
use ratatui::{
    DefaultTerminal,
    crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
};

fn main() -> io::Result<()> {
    // `ratatui::run` restaura la terminal al salir, también si hay un panic.
    ratatui::run(run)
}

fn run(terminal: &mut DefaultTerminal) -> io::Result<()> {
    let start = Instant::now();
    let mut app = App::new();
    while !app.quit {
        let frame_start = Instant::now();
        app.tick(start.elapsed());
        terminal.draw(|frame| view::draw(frame, &app))?;
        if event::poll(FRAME.saturating_sub(frame_start.elapsed()))?
            && let Event::Key(key) = event::read()?
            && let Some(action) = action_for(key, app.scene)
        {
            app.apply(action);
        }
    }
    Ok(())
}

fn action_for(key: KeyEvent, scene: Scene) -> Option<Action> {
    if key.kind != KeyEventKind::Press {
        return None;
    }
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return (key.code == KeyCode::Char('c')).then_some(Action::Quit);
    }
    match key.code {
        KeyCode::Esc | KeyCode::Char('q' | 'Q') => Some(Action::Quit),
        // En el inicio, cualquier otra tecla solo empieza la historia.
        _ if scene == Scene::Title => Some(Action::Start),
        KeyCode::Char(c) => match c.to_ascii_lowercase() {
            'a' => Some(Action::OpenDoor),
            's' => Some(Action::Hide),
            'd' => Some(Action::Speak),
            'g' => Some(Action::ToggleSoft),
            'r' => Some(Action::Restart),
            '0'..='3' => Some(Action::SetGlitch(c as u8 - b'0')),
            _ => None,
        },
        _ => None,
    }
}
