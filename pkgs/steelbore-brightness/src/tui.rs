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
use ratatui::{DefaultTerminal, Frame};

use crate::backlight::Backlight;
use crate::level::{target, Level};
use crate::term;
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

/// Change the level and re-read it. The level is read first too: the keys may
/// have moved it, and a step has to start from where the panel is now.
fn apply(light: &mut Backlight, level: Level) -> io::Result<()> {
    reread(light)?;
    light.write(target(light, level, false))?;
    refresh(light);
    Ok(())
}

fn reread(light: &mut Backlight) -> io::Result<()> {
    let new = light.dir.parent().and_then(|root| {
        crate::backlight::scan(root)
            .into_iter()
            .find(|b| b.name == light.name)
    });
    *light = new.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("cannot read the backlight {}", light.name),
        )
    })?;
    Ok(())
}

/// Re-read for the display; a failed read keeps the last level shown.
fn refresh(light: &mut Backlight) {
    let _ = reread(light);
}

/// Run the full-screen slider until the user quits. `closed` and `forced`
/// decide the keyboard protocol (term.rs); what was decided is returned.
pub fn run(
    mut light: Backlight,
    step: u8,
    theme: &Active,
    closed: Option<&'static str>,
    forced: Option<bool>,
) -> io::Result<term::State> {
    let mut terminal = term::enter()?;
    // Asked once, with the terminal already raw, so no reply is echoed.
    let keyboard = term::keyboard(closed, forced, term::probe);
    let result = session(&mut terminal, &mut light, step, theme, keyboard);
    {
        let _screen = term::screen();
        term::restore();
    }
    result.map(|()| keyboard)
}

/// Draw and read keys until a quit key or an error.
fn session(
    terminal: &mut DefaultTerminal,
    light: &mut Backlight,
    step: u8,
    theme: &Active,
    keyboard: term::State,
) -> io::Result<()> {
    if keyboard.enabled {
        term::push_keyboard()?;
    }
    let mut error: Option<String> = None;
    loop {
        {
            let _screen = term::screen();
            terminal.draw(|f| draw(f, light, error.as_deref(), theme))?;
        }
        if !event::poll(REFRESH)? {
            refresh(light);
            continue;
        }
        match event::read()? {
            Event::Key(k) if k.kind != KeyEventKind::Release => {
                match key(k.code, k.modifiers, step) {
                    Some(Key::Quit) => return Ok(()),
                    Some(Key::Set(level)) => {
                        error = apply(light, level).err().map(|e| e.to_string());
                    }
                    None => {}
                }
            }
            _ => {}
        }
    }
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
    fn a_step_starts_from_the_level_the_panel_has_now() {
        let root = std::env::temp_dir().join(format!("steelbore-step-{}", std::process::id()));
        let panel = root.join("intel_backlight");
        std::fs::create_dir_all(&panel).expect("fake sysfs");
        std::fs::write(panel.join("max_brightness"), "100").expect("max");
        std::fs::write(panel.join("brightness"), "40").expect("level");
        let mut light = crate::backlight::scan(&root).remove(0);
        // The brightness keys move the panel while the slider waits.
        std::fs::write(panel.join("brightness"), "70").expect("level");
        apply(&mut light, Level::Up(5)).expect("apply");
        assert_eq!(light.raw, 75);
        std::fs::remove_dir_all(root).expect("clean up");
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
