// SPDX-License-Identifier: GPL-3.0-or-later
//
// The terminal slider. Colors are the role tokens of the theme resolved for
// this machine (theme.rs); the canvas is painted on truecolor terminals. Keys are CUA and Vim
// (Standard §10). Accessible mode (§18.1) is line in, line out: no redraw.
//
// Rust guideline compliant 2026-05-18

use std::io::{self, BufRead, Write};
use std::time::Duration;

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Gauge, Paragraph};
use ratatui::Frame;

use crate::backlight::Backlight;
use crate::level::{target, Level};
use crate::theme::{nearest_256, Active, Depth, Role};

/// How often the level is re-read, so the keys and the bar show here too.
const REFRESH: Duration = Duration::from_millis(250);
/// The large step (Page Up and Page Down).
const LEAP: u8 = 20;

/// What a key press asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Key {
    Quit,
    Set(Level),
}

fn key(code: KeyCode, modifiers: KeyModifiers, step: u8) -> Option<Key> {
    if modifiers.contains(KeyModifiers::CONTROL) {
        return matches!(code, KeyCode::Char('c' | 'q')).then_some(Key::Quit);
    }
    Some(match code {
        KeyCode::Esc | KeyCode::Char('q') => Key::Quit,
        KeyCode::Right | KeyCode::Up | KeyCode::Char('l' | 'k' | '+') => Key::Set(Level::Up(step)),
        KeyCode::Left | KeyCode::Down | KeyCode::Char('h' | 'j' | '-') => {
            Key::Set(Level::Down(step))
        }
        KeyCode::PageUp => Key::Set(Level::Up(LEAP)),
        KeyCode::PageDown => Key::Set(Level::Down(LEAP)),
        KeyCode::Home => Key::Set(Level::To(1)),
        KeyCode::End => Key::Set(Level::To(100)),
        // 1-9 are 10-90 %, 0 is 100 %.
        KeyCode::Char(c @ '0'..='9') => {
            let digit = u8::try_from(c.to_digit(10)?).ok()?;
            Key::Set(Level::To(if digit == 0 {
                100
            } else {
                digit.saturating_mul(10)
            }))
        }
        _ => return None,
    })
}

/// A role's color at the terminal's depth; under `steelbore-mono` the
/// terminal's own default.
fn color(theme: &Active, role: Role) -> Color {
    match (theme.rgb(role), theme.depth) {
        (Some((r, g, b)), Depth::True) => Color::Rgb(r, g, b),
        (Some(rgb), Depth::Indexed) => Color::Indexed(nearest_256(rgb)),
        _ => Color::Reset,
    }
}

fn draw(frame: &mut Frame, light: &Backlight, error: Option<&str>, theme: &Active) {
    let mut base = Style::new().fg(color(theme, Role::Foreground));
    if let Some((r, g, b)) = theme.canvas() {
        base = base.bg(Color::Rgb(r, g, b));
    }
    frame.render_widget(Block::new().style(base), frame.area());
    let [gauge_area, help_area] =
        Layout::vertical([Constraint::Length(3), Constraint::Length(2)]).areas(frame.area());
    let filled = color(theme, Role::Accent);
    let gauge = if filled == Color::Reset {
        Style::new().add_modifier(Modifier::REVERSED)
    } else {
        Style::new().fg(filled)
    };
    frame.render_widget(
        Gauge::default()
            .block(
                Block::bordered()
                    .border_style(Style::new().fg(color(theme, Role::Structure)))
                    .title(Line::styled(
                        format!(" Brightness: {} ", light.name),
                        color(theme, Role::Focus),
                    )),
            )
            .gauge_style(gauge)
            .percent(u16::from(light.percent())),
        gauge_area,
    );
    let help = error.map_or_else(
        || Line::from("←/→ h/l step  PgUp/PgDn 20  Home/End  1-9,0 presets  q quit"),
        |e| Line::styled(format!("[ERROR] {e}"), color(theme, Role::Error)),
    );
    frame.render_widget(Paragraph::new(help), help_area);
}

/// Change the level and re-read it.
fn apply(light: &mut Backlight, level: Level) -> io::Result<()> {
    light.write(target(light, level, false))?;
    refresh(light);
    Ok(())
}

fn refresh(light: &mut Backlight) {
    if let Some(root) = light.dir.parent() {
        if let Some(new) = crate::backlight::scan(root)
            .into_iter()
            .find(|b| b.name == light.name)
        {
            *light = new;
        }
    }
}

/// Run the full-screen slider until the user quits.
pub fn run(mut light: Backlight, step: u8, theme: &Active) -> io::Result<()> {
    let mut terminal = ratatui::try_init()?;
    let mut error: Option<String> = None;
    let result = loop {
        if let Err(e) = terminal.draw(|f| draw(f, &light, error.as_deref(), theme)) {
            break Err(e);
        }
        match event::poll(REFRESH) {
            Ok(false) => refresh(&mut light),
            Ok(true) => match event::read() {
                Ok(Event::Key(k)) if k.kind != KeyEventKind::Release => {
                    match key(k.code, k.modifiers, step) {
                        Some(Key::Quit) => break Ok(()),
                        Some(Key::Set(level)) => {
                            error = apply(&mut light, level).err().map(|e| e.to_string());
                        }
                        None => {}
                    }
                }
                Ok(_) => {}
                Err(e) => break Err(e),
            },
            Err(e) => break Err(e),
        }
    };
    ratatui::restore();
    result
}

/// Accessible mode: announce the level, read `+`, `-`, a number or `q`.
pub fn run_linear(mut light: Backlight, step: u8) -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "Brightness {} percent.", light.percent())?;
    writeln!(out, "Type a number, + or -, then Enter. q quits.")?;
    for line in io::stdin().lock().lines() {
        let line = line?;
        let level = match line.trim() {
            "q" | "quit" => break,
            "+" => Ok(Level::Up(step)),
            "-" => Ok(Level::Down(step)),
            other => other.parse(),
        };
        match level {
            Ok(level) => {
                apply(&mut light, level)?;
                writeln!(out, "Brightness {} percent.", light.percent())?;
            }
            Err(e) => writeln!(out, "[ERROR] {e}")?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cua_and_vim_keys_agree() {
        let k = |c| key(c, KeyModifiers::NONE, 5);
        assert_eq!(k(KeyCode::Right), k(KeyCode::Char('l')));
        assert_eq!(k(KeyCode::Left), k(KeyCode::Char('h')));
        assert_eq!(k(KeyCode::Char('0')), Some(Key::Set(Level::To(100))));
        assert_eq!(k(KeyCode::Char('3')), Some(Key::Set(Level::To(30))));
        assert_eq!(k(KeyCode::Esc), Some(Key::Quit));
        assert_eq!(k(KeyCode::Char('x')), None);
    }

    #[test]
    fn the_screen_shows_the_level() {
        let light = Backlight {
            name: "intel_backlight".to_owned(),
            dir: std::path::PathBuf::new(),
            raw: 40,
            max: 100,
        };
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(70, 5)).expect("backend");
        terminal
            .draw(|f| {
                draw(
                    f,
                    &light,
                    None,
                    &Active::resolve(&crate::theme::Inputs::default()),
                );
            })
            .expect("draw");
        let text: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect();
        assert!(text.contains("40%") && text.contains("intel_backlight"));
    }
}
