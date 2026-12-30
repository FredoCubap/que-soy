//! Prueba jugable: una habitación de noche, una conversación y una puerta que abre la pantalla.

mod app;
mod console;
mod eye;
mod glitch;
mod night;
mod raw;
mod script;
mod shell;
mod sound;
mod view;

use std::{
    io::{self, stdout},
    panic,
    time::Instant,
};

use app::{Action, App, FRAME, Scene};
use ratatui::{
    DefaultTerminal,
    crossterm::{
        event::{
            self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
            KeyModifiers,
        },
        execute,
    },
};
use sound::Sound;

fn main() -> io::Result<()> {
    // Si algo falla, la terminal no debe quedarse enviando los movimientos del mouse.
    let default_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let _ = execute!(stdout(), DisableMouseCapture);
        default_hook(info);
    }));
    // `ratatui::run` restaura lo demás al salir, también si hay un panic.
    ratatui::run(|terminal| {
        execute!(stdout(), EnableMouseCapture)?;
        let result = run(terminal);
        execute!(stdout(), DisableMouseCapture)?;
        result
    })
}

fn run(terminal: &mut DefaultTerminal) -> io::Result<()> {
    let start = Instant::now();
    let mut app = App::new();
    let mut sound = Sound::prepare();
    while !app.quit {
        let frame_start = Instant::now();
        app.tick(start.elapsed());
        sound.follow(app.raw().is_some());
        let area = terminal.draw(|frame| view::draw(frame, &app))?.area;
        // El mouse manda muchos eventos: se atienden todos y se dibuja una vez por cuadro.
        while !app.quit && event::poll(FRAME.saturating_sub(frame_start.elapsed()))? {
            match event::read()? {
                Event::Key(key) => {
                    if let Some(action) = action_for(key, &app) {
                        app.apply(action);
                    }
                }
                Event::Mouse(mouse) => app.point(
                    (mouse.column as f32 + 0.5) / area.width.max(1) as f32,
                    (mouse.row as f32 + 0.5) / area.height.max(1) as f32,
                ),
                _ => {}
            }
        }
    }
    Ok(())
}

fn action_for(key: KeyEvent, app: &App) -> Option<Action> {
    if key.kind != KeyEventKind::Press {
        return None;
    }
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return (key.code == KeyCode::Char('c')).then_some(Action::Quit);
    }
    // Con la terminal abierta, las letras son para escribir.
    if app.shell.open {
        return match key.code {
            KeyCode::Esc | KeyCode::Tab => Some(Action::ToggleShell),
            KeyCode::Enter => Some(Action::Submit),
            KeyCode::Backspace => Some(Action::Erase),
            KeyCode::Char(c) => Some(Action::Type(c)),
            _ => None,
        };
    }
    match key.code {
        KeyCode::Esc | KeyCode::Char('q' | 'Q') => Some(Action::Quit),
        // En el inicio, cualquier otra tecla solo empieza la historia.
        _ if app.scene == Scene::Title => Some(Action::Start),
        KeyCode::Tab => Some(Action::ToggleShell),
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
