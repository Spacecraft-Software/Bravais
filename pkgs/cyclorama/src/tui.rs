// SPDX-License-Identifier: GPL-3.0-or-later
//
// The picker: the library on the left, a preview of the highlighted image on
// the right, drawn with half-block cells (two pixels per cell, top in the
// foreground colour and bottom in the background colour) so it works in any
// truecolour terminal without a graphics protocol.
//
// Concurrency (Standard §3.2): decoding a multi-megapixel JPEG takes tens to
// hundreds of milliseconds, too long to block key handling, so one worker
// thread owns decoding. The UI thread sends it (path, size) requests over a
// channel and polls for finished previews; requests it no longer needs are
// dropped by the worker, which always skips to the newest one. One worker is
// enough: the user looks at one image at a time, and a pool would only race
// to decode images that are already off screen.
//
// Keys: CUA and Vim both (Standard §10) — arrows / j k, PgUp PgDn, Home End /
// g G, `/` filter, Enter set everywhere, `a` apply to this session only,
// Esc / q quit. In accessible mode (Standard §18) `linear` replaces the
// full-screen picker with a numbered list and a prompt.

use std::io::{BufRead as _, Write as _};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use image::RgbImage;
use image::imageops::FilterType;
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph};

use crate::library::Image;
use crate::theme::Theme;

/// What the user chose to do with the picked image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Set,
    Apply,
}

/// The outcome of one key press.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Continue,
    Quit,
    Pick(Action, PathBuf),
}

/// How often the UI wakes without input, to collect finished previews.
const TICK: Duration = Duration::from_millis(50);
/// Rows PgUp/PgDn move.
const PAGE: usize = 10;

#[derive(Debug)]
struct Request {
    path: PathBuf,
    width: u32,
    height: u32,
}

#[derive(Debug)]
struct Preview {
    path: PathBuf,
    width: u32,
    height: u32,
    /// `None` when the image could not be decoded.
    pixels: Option<RgbImage>,
}

/// The decode worker: always serves the newest pending request.
fn spawn_worker() -> (mpsc::Sender<Request>, mpsc::Receiver<Preview>) {
    let (req_tx, req_rx) = mpsc::channel::<Request>();
    let (res_tx, res_rx) = mpsc::channel::<Preview>();
    std::thread::spawn(move || {
        while let Ok(mut req) = req_rx.recv() {
            while let Ok(newer) = req_rx.try_recv() {
                req = newer;
            }
            let pixels = crate::apply::decode(&req.path).ok().map(|img| {
                img.resize(req.width, req.height, FilterType::Triangle)
                    .to_rgb8()
            });
            let done = Preview {
                path: req.path,
                width: req.width,
                height: req.height,
                pixels,
            };
            if res_tx.send(done).is_err() {
                break; // the UI is gone
            }
        }
    });
    (req_tx, res_rx)
}

#[derive(Debug)]
struct App<'a> {
    images: &'a [Image],
    theme: &'a Theme,
    filter: String,
    filtering: bool,
    /// Indices into `images` that match the filter.
    visible: Vec<usize>,
    state: ListState,
    preview: Option<Preview>,
    requested: Option<(PathBuf, u32, u32)>,
}

impl<'a> App<'a> {
    fn new(images: &'a [Image], theme: &'a Theme) -> Self {
        let mut app = Self {
            images,
            theme,
            filter: String::new(),
            filtering: false,
            visible: Vec::new(),
            state: ListState::default(),
            preview: None,
            requested: None,
        };
        app.refilter();
        let start = images.iter().position(|i| i.configured).unwrap_or(0);
        app.state
            .select(app.visible.iter().position(|&v| v == start).or(Some(0)));
        app
    }

    fn refilter(&mut self) {
        let needle = self.filter.to_lowercase();
        self.visible = (0..self.images.len())
            .filter(|&i| {
                self.images
                    .get(i)
                    .is_some_and(|img| img.name.to_lowercase().contains(&needle))
            })
            .collect();
        let sel = self
            .state
            .selected()
            .unwrap_or(0)
            .min(self.visible.len().saturating_sub(1));
        self.state.select((!self.visible.is_empty()).then_some(sel));
    }

    fn current(&self) -> Option<&Image> {
        let i = *self.visible.get(self.state.selected()?)?;
        self.images.get(i)
    }

    fn step(&mut self, delta: isize) {
        let Some(last) = self.visible.len().checked_sub(1) else {
            return;
        };
        let cur = self.state.selected().unwrap_or(0);
        let next = cur.saturating_add_signed(delta).min(last);
        self.state.select(Some(next));
    }

    /// Handle one key.
    fn key(&mut self, k: KeyEvent) -> Step {
        if k.kind != KeyEventKind::Press {
            return Step::Continue;
        }
        if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
            return Step::Quit;
        }
        // Ctrl and Alt chords are not ours (Standard §10: leave them to the
        // terminal and assistive technology); Shift is part of `G`.
        if k.modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            return Step::Continue;
        }
        if self.filtering {
            match k.code {
                KeyCode::Esc => {
                    self.filter.clear();
                    self.filtering = false;
                    self.refilter();
                }
                KeyCode::Enter => self.filtering = false,
                KeyCode::Backspace => {
                    self.filter.pop();
                    self.refilter();
                }
                KeyCode::Char(c) if !c.is_control() => {
                    self.filter.push(c);
                    self.refilter();
                }
                KeyCode::Up => self.step(-1),
                KeyCode::Down => self.step(1),
                _ => {}
            }
            return Step::Continue;
        }
        match k.code {
            KeyCode::Esc | KeyCode::Char('q') => return Step::Quit,
            KeyCode::Up | KeyCode::Char('k') => self.step(-1),
            KeyCode::Down | KeyCode::Char('j') => self.step(1),
            KeyCode::PageUp => self.step(-isize::try_from(PAGE).unwrap_or(1)),
            KeyCode::PageDown => self.step(isize::try_from(PAGE).unwrap_or(1)),
            KeyCode::Home | KeyCode::Char('g') => {
                self.state.select((!self.visible.is_empty()).then_some(0));
            }
            KeyCode::End | KeyCode::Char('G') => {
                self.state.select(self.visible.len().checked_sub(1));
            }
            KeyCode::Char('/') => self.filtering = true,
            KeyCode::Enter => return self.pick(Action::Set),
            KeyCode::Char('a') => return self.pick(Action::Apply),
            _ => {}
        }
        Step::Continue
    }

    fn pick(&self, action: Action) -> Step {
        self.current()
            .map_or(Step::Continue, |i| Step::Pick(action, i.path.clone()))
    }

    fn base(&self) -> Style {
        Style::new()
            .fg(self.theme.foreground)
            .bg(self.theme.background)
    }

    fn highlight(&self) -> Style {
        if self.theme.focus_reverse {
            Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
        } else {
            Style::new()
                .fg(self.theme.background)
                .bg(self.theme.focus)
                .add_modifier(Modifier::BOLD)
        }
    }

    fn draw(&mut self, f: &mut Frame<'_>) -> Option<Request> {
        let area = f.area();
        f.render_widget(Block::new().style(self.base()), area);
        let [main, status] =
            Layout::vertical([Constraint::Min(3), Constraint::Length(1)]).areas(area);
        let [left, right] =
            Layout::horizontal([Constraint::Percentage(35), Constraint::Percentage(65)])
                .areas(main);

        let border = Style::new().fg(self.theme.border);
        let title = Style::new()
            .fg(self.theme.accent)
            .add_modifier(Modifier::BOLD);
        let items: Vec<ListItem<'_>> = self
            .visible
            .iter()
            .filter_map(|&i| self.images.get(i))
            .map(|img| {
                let mark = if img.configured { "* " } else { "  " };
                ListItem::new(format!("{mark}{}", img.name))
            })
            .collect();
        let list = List::new(items)
            .block(
                Block::new()
                    .borders(Borders::ALL)
                    .border_style(border)
                    .title(Span::styled(" Deco-R ", title)),
            )
            .style(self.base())
            .highlight_style(self.highlight())
            .highlight_symbol("> ");
        f.render_stateful_widget(list, left, &mut self.state);

        let caption = self
            .current()
            .map_or_else(String::new, |i| match (i.width, i.height) {
                (Some(w), Some(h)) => format!(" {w}x{h} "),
                _ => String::new(),
            });
        let block = Block::new()
            .borders(Borders::ALL)
            .border_style(border)
            .title(Span::styled(" Preview ", title))
            .title_bottom(Line::from(caption));
        let inner = block.inner(right);
        f.render_widget(block, right);

        let want = self.current().map(|i| {
            (
                i.path.clone(),
                u32::from(inner.width),
                u32::from(inner.height) * 2,
            )
        });
        let mut request = None;
        if let Some((path, w, h)) = want {
            match &self.preview {
                Some(p) if p.path == path && p.width == w && p.height == h => match &p.pixels {
                    Some(px) => paint(f.buffer_mut(), inner, px),
                    None => f.render_widget(
                        Paragraph::new("cannot decode this image")
                            .style(Style::new().fg(self.theme.error)),
                        inner,
                    ),
                },
                _ => {
                    f.render_widget(Paragraph::new("loading…").style(self.base()), inner);
                    if self.requested.as_ref() != Some(&(path.clone(), w, h)) && w > 0 && h > 0 {
                        self.requested = Some((path.clone(), w, h));
                        request = Some(Request {
                            path,
                            width: w,
                            height: h,
                        });
                    }
                }
            }
        }

        let line = if self.filtering {
            Line::from(vec![
                Span::styled(" filter: ", Style::new().add_modifier(Modifier::BOLD)),
                Span::raw(format!("{}_", self.filter)),
                Span::raw("   Enter keep  Esc clear"),
            ])
        } else {
            Line::from(format!(
                " {}/{}  Enter set everywhere  a this session  / filter  q quit",
                self.visible.len(),
                self.images.len()
            ))
        };
        // The status bar is a `surface` fill under `foreground` text only:
        // surfaces are fills, never text (§11.0.1), and status colours on a
        // surface drop below AA on some palettes.
        let bar = Style::new()
            .fg(self.theme.foreground)
            .bg(self.theme.surface);
        f.render_widget(Paragraph::new(line).style(bar), status);
        request
    }
}

/// Draw `px` centred in `area`, two pixel rows per cell.
fn paint(buf: &mut Buffer, area: Rect, px: &RgbImage) {
    let cols = u16::try_from(px.width())
        .unwrap_or(u16::MAX)
        .min(area.width);
    let rows = u16::try_from(px.height().div_ceil(2))
        .unwrap_or(u16::MAX)
        .min(area.height);
    let x0 = area.x + (area.width - cols) / 2;
    let y0 = area.y + (area.height - rows) / 2;
    let rgb = |x: u32, y: u32| {
        px.get_pixel_checked(x, y)
            .map(|p| Color::Rgb(p[0], p[1], p[2]))
    };
    for cy in 0..rows {
        for cx in 0..cols {
            let (x, y) = (u32::from(cx), u32::from(cy) * 2);
            let Some(top) = rgb(x, y) else { continue };
            let bottom = rgb(x, y + 1).unwrap_or(top);
            if let Some(cell) = buf.cell_mut((x0 + cx, y0 + cy)) {
                cell.set_symbol("▀").set_fg(top).set_bg(bottom);
            }
        }
    }
}

/// The full-screen picker. Returns the chosen action, or `None` on quit.
pub fn run(images: &[Image], theme: &Theme) -> Result<Option<(Action, PathBuf)>> {
    let mut terminal = ratatui::init();
    let result = event_loop(&mut terminal, images, theme);
    ratatui::restore();
    result
}

fn event_loop(
    terminal: &mut ratatui::DefaultTerminal,
    images: &[Image],
    theme: &Theme,
) -> Result<Option<(Action, PathBuf)>> {
    let (tx, rx) = spawn_worker();
    let mut app = App::new(images, theme);
    loop {
        while let Ok(p) = rx.try_recv() {
            app.preview = Some(p);
        }
        let mut request = None;
        terminal.draw(|f| request = app.draw(f))?;
        if let Some(r) = request {
            let _ = tx.send(r);
        }
        if event::poll(TICK)?
            && let Event::Key(k) = event::read()?
        {
            match app.key(k) {
                Step::Continue => {}
                Step::Quit => return Ok(None),
                Step::Pick(action, path) => return Ok(Some((action, path))),
            }
        }
    }
}

/// Accessible mode: a numbered list and one prompt, no redraw.
pub fn linear(images: &[Image]) -> Result<Option<(Action, PathBuf)>> {
    let mut out = std::io::stdout().lock();
    for (n, img) in images.iter().enumerate() {
        let mark = if img.configured { " (current)" } else { "" };
        writeln!(out, "{}. {}{mark}", n + 1, img.name)?;
    }
    drop(out);
    // Empty input quits; anything else that is not a listed number asks
    // again rather than exiting as if the user had quit.
    loop {
        let mut out = std::io::stdout().lock();
        write!(
            out,
            "Number to set everywhere, a and a number for this session only, Enter to quit: "
        )?;
        out.flush()?;
        drop(out);
        let mut line = String::new();
        if std::io::stdin().lock().read_line(&mut line)? == 0 {
            return Ok(None); // end of input
        }
        let input = line.trim();
        if input.is_empty() {
            return Ok(None);
        }
        match parse_choice(input, images) {
            Some(choice) => return Ok(Some(choice)),
            None => println!("'{input}' is not a number from 1 to {}.", images.len()),
        }
    }
}

fn parse_choice(input: &str, images: &[Image]) -> Option<(Action, PathBuf)> {
    let (action, num) = match input.strip_prefix('a') {
        Some(rest) => (Action::Apply, rest.trim()),
        None => (Action::Set, input),
    };
    let n: usize = num.parse().ok()?;
    images
        .get(n.checked_sub(1)?)
        .map(|i| (action, i.path.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn img(name: &str) -> Image {
        Image {
            name: name.into(),
            path: PathBuf::from("/lib").join(name),
            bytes: 0,
            width: None,
            height: None,
            configured: false,
        }
    }

    #[test]
    fn linear_choices() {
        let imgs = [img("a.png"), img("b.png")];
        assert_eq!(
            parse_choice("2", &imgs),
            Some((Action::Set, PathBuf::from("/lib/b.png")))
        );
        assert_eq!(
            parse_choice("a 1", &imgs),
            Some((Action::Apply, PathBuf::from("/lib/a.png")))
        );
        assert_eq!(parse_choice("0", &imgs), None);
        assert_eq!(parse_choice("3", &imgs), None);
        assert_eq!(parse_choice("", &imgs), None);
    }

    #[test]
    fn filter_and_keys() {
        let imgs = [img("Nebula.png"), img("galaxy.jpg"), img("nebula-2.webp")];
        let theme = crate::theme::resolve_live(None, false, false);
        let mut app = App::new(&imgs, &theme);
        let press = |c| KeyEvent::new(c, KeyModifiers::NONE);
        app.key(press(KeyCode::Char('/')));
        for c in "neb".chars() {
            app.key(press(KeyCode::Char(c)));
        }
        assert_eq!(app.visible, vec![0, 2]);
        app.key(press(KeyCode::Enter));
        app.key(press(KeyCode::Char('j')));
        assert_eq!(
            app.current().map(|i| i.name.as_str()),
            Some("nebula-2.webp")
        );
        let step = app.key(press(KeyCode::Char('a')));
        assert_eq!(
            step,
            Step::Pick(Action::Apply, PathBuf::from("/lib/nebula-2.webp"))
        );
        let alt_q = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::ALT);
        assert_eq!(app.key(alt_q), Step::Continue);
        assert_eq!(app.key(press(KeyCode::Char('q'))), Step::Quit);
    }
}

// Rust guideline compliant 2026-05-18
