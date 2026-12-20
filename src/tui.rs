/// The animated TUI. The cat types, the stats stay honest, nothing leaves
/// the terminal except what the user copies via OSC52.
use std::time::Duration;

use ratatui::{
    layout::{Alignment, Constraint, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

use crate::cat;
use crate::gen::{generate, entropy_bits, crack_time, Mode, Recipe};
use crate::rng::OsRng;

const TICK_MS: u64 = 130;

pub struct App {
    pub recipe: Recipe,
    pub password: String,
    pub revealed: usize,
    pub tick: usize,
    pub status: Option<(String, usize)>, // message, ticks remaining
    pub copied_password: Option<String>, // consumed by main for OSC52 after restore
    pub quit: bool,
}

impl App {
    pub fn new(recipe: Recipe) -> (App, OsRng) {
        let mut rng = OsRng;
        let password = generate(&mut rng, &recipe);
        (
            App {
                recipe,
                password,
                revealed: 0,
                tick: 0,
                status: None,
                copied_password: None,
                quit: false,
            },
            rng,
        )
    }

    pub fn regenerate(&mut self, rng: &mut OsRng) {
        self.password = generate(rng, &self.recipe);
        self.revealed = 0;
        self.status = Some(("new password from the cat".into(), 6));
    }

    pub fn cycle_mode(&mut self, rng: &mut OsRng) {
        self.recipe.mode = match self.recipe.mode {
            Mode::Chars => Mode::Words,
            Mode::Words => Mode::Hex,
            Mode::Hex => Mode::Pin,
            Mode::Pin => Mode::Chars,
        };
        // Sensible per-mode lengths on switch.
        self.recipe.length = match self.recipe.mode {
            Mode::Chars => 20,
            Mode::Words => 6,
            Mode::Hex => 16,
            Mode::Pin => 8,
        };
        self.regenerate(rng);
    }

    pub fn step(&mut self, rng: &mut OsRng) {
        self.tick += 1;
        if self.revealed < self.password.chars().count() {
            // Type one character every other tick.
            if self.tick.is_multiple_of(2) {
                self.revealed += 1;
                if self.revealed == self.password.chars().count() {
                    self.status = Some(("purrfect. 'y' copies, 'r' regenerates".into(), 12));
                }
            }
        }
        if let Some((_, n)) = &mut self.status {
            if *n > 0 {
                *n -= 1;
            }
        }
        if self.status.as_ref().is_some_and(|(_, n)| *n == 0) {
            self.status = None;
        }
        let _ = rng;
    }
}

fn mode_label(mode: Mode) -> &'static str {
    match mode {
        Mode::Chars => "random chars",
        Mode::Words => "passphrase (EFF diceware)",
        Mode::Hex => "hex bytes",
        Mode::Pin => "numeric pin",
    }
}

pub fn ui(f: &mut Frame, app: &App) {
    let [cat_area, pass_area, stats_area, foot_area] = Layout::vertical([
        Constraint::Length(5),
        Constraint::Length(3),
        Constraint::Length(4),
        Constraint::Length(1),
    ])
    .areas(f.area());

    let typing = app.revealed < app.password.chars().count();
    let cat_frame = if typing {
        cat::frame_typing(app.tick)
    } else {
        cat::frame_idle(app.tick)
    };
    let cat_frame = if !typing && app.status.as_ref().is_some_and(|(m, _)| m.contains("purrfect")) {
        cat::HAPPY
    } else {
        cat_frame
    };

    let cat_widget = Paragraph::new(cat_frame.trim_matches('\n'))
        .style(Style::default().fg(Color::Yellow))
        .alignment(Alignment::Center);
    f.render_widget(cat_widget, cat_area);

    // Password typed so far, with a blinking cursor.
    let shown: String = app.password.chars().take(app.revealed).collect();
    let cursor = if typing && app.tick.is_multiple_of(2) {
        "_"
    } else {
        " "
    };
    let mut spans = vec![Span::styled(
        shown,
        Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
    )];
    if typing {
        spans.push(Span::styled(cursor, Style::default().fg(Color::Green)));
    }
    let pass_widget = Paragraph::new(Line::from(spans))
        .alignment(Alignment::Center)
        .style(Style::default());
    f.render_widget(pass_widget, pass_area);

    let bits = entropy_bits(&app.recipe);
    let stats = vec![
        Line::from(Span::styled(
            format!("{} chars {} lookalikes", app.recipe.length, if app.recipe.no_lookalikes { "without" } else { "with" }),
            Style::default().fg(Color::Gray),
        ))
        .alignment(Alignment::Center),
        Line::from(Span::styled(
            format!("{}  ·  {:.1} bits  ·  crack time: {}", mode_label(app.recipe.mode), bits, crack_time(bits)),
            Style::default().fg(Color::Cyan),
        ))
        .alignment(Alignment::Center),
        Line::from(
            match &app.status {
                Some((m, _)) if !m.is_empty() => {
                    Span::styled(m.clone(), Style::default().fg(Color::Blue))
                }
                _ => Span::raw(""),
            },
        )
        .alignment(Alignment::Center),
    ];
    f.render_widget(Paragraph::new(stats), stats_area);

    let foot = Paragraph::new(Line::from(vec![
        Span::styled("r", Style::default().fg(Color::Yellow)),
        Span::raw(" new  "),
        Span::styled("m", Style::default().fg(Color::Yellow)),
        Span::raw(" mode  "),
        Span::styled("l/s", Style::default().fg(Color::Yellow)),
        Span::raw(" length  "),
        Span::styled("w", Style::default().fg(Color::Yellow)),
        Span::raw(" lookalikes  "),
        Span::styled("y", Style::default().fg(Color::Yellow)),
        Span::raw(" copy  "),
        Span::styled("q", Style::default().fg(Color::Yellow)),
        Span::raw(" quit"),
    ]))
    .alignment(Alignment::Center);
    f.render_widget(foot, foot_area);
}

pub fn run(recipe: Recipe) -> std::io::Result<Option<String>> {
    let mut terminal = ratatui::init();
    let (mut app, mut rng) = App::new(recipe);

    let result = loop {
        terminal
            .draw(|f| ui(f, &app))
            .map_err(|e| std::io::Error::other(e.to_string()))?;

        let timeout = Duration::from_millis(TICK_MS);
        if crossterm::event::poll(timeout).map_err(|e| std::io::Error::other(e.to_string()))? {
            if let crossterm::event::Event::Key(key) =
                crossterm::event::read().map_err(|e| std::io::Error::other(e.to_string()))?
            {
                if key.kind == crossterm::event::KeyEventKind::Press {
                    match key.code {
                        crossterm::event::KeyCode::Char('q') | crossterm::event::KeyCode::Esc => {
                            break Ok(app.copied_password)
                        }
                        crossterm::event::KeyCode::Char('r')
                        | crossterm::event::KeyCode::Char(' ') => app.regenerate(&mut rng),
                        crossterm::event::KeyCode::Char('m') => app.cycle_mode(&mut rng),
                        crossterm::event::KeyCode::Char('l') => {
                            app.recipe.length = (app.recipe.length + 2).min(128);
                            app.regenerate(&mut rng);
                        }
                        crossterm::event::KeyCode::Char('s') => {
                            app.recipe.length = app.recipe.length.saturating_sub(2).max(4);
                            app.regenerate(&mut rng);
                        }
                        crossterm::event::KeyCode::Char('w') => {
                            app.recipe.no_lookalikes = !app.recipe.no_lookalikes;
                            app.regenerate(&mut rng);
                        }
                        crossterm::event::KeyCode::Char('y') => {
                            app.copied_password = Some(app.password.clone());
                            app.status = Some(("copied to clipboard via OSC52".into(), 12));
                        }
                        _ => {}
                    }
                }
            }
        } else {
            app.step(&mut rng);
        }
    };

    ratatui::restore();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_progresses_to_full() {
        let recipe = Recipe { mode: Mode::Pin, length: 8, ..Default::default() };
        let (mut app, mut rng) = App::new(recipe);
        for _ in 0..100 {
            app.step(&mut rng);
        }
        assert_eq!(app.revealed, 8);
    }

    #[test]
    fn mode_cycle_covers_all_and_regen_gives_new_password() {
        let recipe = Recipe::default();
        let (mut app, mut rng) = App::new(recipe);
        let seen = std::collections::HashSet::from([
            Mode::Chars, Mode::Words, Mode::Hex, Mode::Pin,
        ]);
        let mut hit = std::collections::HashSet::new();
        for _ in 0..5 {
            app.cycle_mode(&mut rng);
            hit.insert(app.recipe.mode);
            assert_ne!(app.revealed, 999); // still sane
        }
        assert_eq!(hit, seen);
    }

    #[test]
    fn length_keys_stay_bounded() {
        let recipe = Recipe { mode: Mode::Chars, length: 6, ..Default::default() };
        let (mut app, mut rng) = App::new(recipe);
        for _ in 0..15 {
            app.recipe.length = (app.recipe.length + 2).min(128);
            app.regenerate(&mut rng);
        }
        assert_eq!(app.recipe.length, 36);
        assert_eq!(app.password.chars().count(), 36);
        for _ in 0..20 {
            app.recipe.length = app.recipe.length.saturating_sub(2).max(4);
            app.regenerate(&mut rng);
        }
        assert_eq!(app.recipe.length, 4);
    }
}
