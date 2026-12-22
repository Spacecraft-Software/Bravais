// SPDX-License-Identifier: GPL-3.0-or-later
//
// `--format explore`: browse the records of a list command (CLI Standard,
// tui-explore). It shows the same data as `--json` and changes no menu entry;
// everything it can do has a plain command.
//
// `View` holds the state and handles keys without touching a terminal, so the
// tests drive it directly. `run` owns the terminal: it draws on stderr's
// alternate screen, and puts the terminal back on return, on a panic and on a
// signal.
//
// CUA and Vim keys are both live. Every key can be changed in the settings
// file (config.rs, `keys`). Insert and Caps Lock belong to screen readers and
// cannot be bound (Standard §10).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs::OpenOptions;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use crossterm::{cursor, execute};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::{Frame, Terminal};
use serde_json::Value;
use unicode_width::UnicodeWidthStr;

use crate::output::{clean, Response};
use crate::table::{cell, pad, role};
use crate::theme::{self, Depth, Role};

/// Longest text accepted by the search and file name prompts.
const MAX_INPUT: usize = 255;
/// Longest key sequence a settings file may bind.
const MAX_SEQUENCE: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Top,
    Bottom,
    Focus,
    Open,
    Mark,
    Search,
    Next,
    Previous,
    Sort,
    Export,
    Help,
    Back,
    Quit,
}

/// Action, its name in the settings file, its keys, and what it does.
const BINDINGS: [(Action, &str, &[&str], &str); 19] = [
    (Action::Up, "up", &["up", "k"], "move up"),
    (Action::Down, "down", &["down", "j"], "move down"),
    (Action::Left, "left", &["left", "h"], "previous column"),
    (Action::Right, "right", &["right", "l"], "next column"),
    (Action::PageUp, "page-up", &["pageup", "ctrl+b"], "page up"),
    (
        Action::PageDown,
        "page-down",
        &["pagedown", "ctrl+f"],
        "page down",
    ),
    (Action::Top, "top", &["home", "g g"], "first row"),
    (Action::Bottom, "bottom", &["end", "G"], "last row"),
    (
        Action::Focus,
        "focus",
        &["tab", "w"],
        "cycle through the columns",
    ),
    (
        Action::Open,
        "open",
        &["enter"],
        "show every field of the row",
    ),
    (
        Action::Mark,
        "mark",
        &["space"],
        "mark the row; marked rows are printed on exit",
    ),
    (
        Action::Search,
        "search",
        &["/"],
        "show only rows that contain a text",
    ),
    (Action::Next, "next", &["f3", "n"], "next match"),
    (
        Action::Previous,
        "previous",
        &["shift+f3", "N"],
        "previous match",
    ),
    (
        Action::Sort,
        "sort",
        &["s"],
        "sort by this column: up, down, off",
    ),
    (
        Action::Export,
        "export",
        &["e"],
        "write the rows shown to a JSON file",
    ),
    (Action::Help, "help", &["f1", "?"], "this list"),
    (
        Action::Back,
        "back",
        &["esc"],
        "close, clear the search, or quit",
    ),
    (Action::Quit, "quit", &["q", ": q", "ctrl+c"], "quit"),
];

type Key = (KeyCode, KeyModifiers);

/// The active key bindings.
#[derive(Debug)]
pub struct Keys(Vec<(Vec<Key>, Action)>);

fn parse_key(text: &str) -> Option<Key> {
    let mut mods = KeyModifiers::NONE;
    let mut rest = text;
    while let Some((head, tail)) = rest.split_once('+').filter(|(_, t)| !t.is_empty()) {
        mods |= match head {
            "ctrl" => KeyModifiers::CONTROL,
            "alt" => KeyModifiers::ALT,
            "shift" => KeyModifiers::SHIFT,
            _ => return None,
        };
        rest = tail;
    }
    let code = match rest {
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        "pageup" => KeyCode::PageUp,
        "pagedown" => KeyCode::PageDown,
        "enter" => KeyCode::Enter,
        "esc" => KeyCode::Esc,
        "tab" => KeyCode::Tab,
        "space" => KeyCode::Char(' '),
        "backspace" => KeyCode::Backspace,
        "delete" => KeyCode::Delete,
        _ => {
            let mut chars = rest.chars();
            match (chars.next(), chars.as_str()) {
                (Some(c), "") => KeyCode::Char(c),
                (Some('f'), n) => KeyCode::F(n.parse().ok().filter(|n| (1..=24).contains(n))?),
                _ => return None,
            }
        }
    };
    Some((code, mods))
}

fn pressed(k: KeyEvent) -> Key {
    let mut mods = k.modifiers & (KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SHIFT);
    // The character already says whether Shift was down.
    if matches!(k.code, KeyCode::Char(_)) {
        mods -= KeyModifiers::SHIFT;
    }
    (k.code, mods)
}

impl Keys {
    /// The defaults, with the actions `changed` names bound to its keys.
    pub fn new(changed: &BTreeMap<String, Vec<String>>) -> Result<Self, String> {
        let mut out: Vec<(Vec<Key>, Action)> = Vec::new();
        if let Some(bad) = changed
            .keys()
            .find(|k| !BINDINGS.iter().any(|(_, name, ..)| name == k))
        {
            return Err(format!("no action `{bad}` to bind a key to"));
        }
        for (action, name, defaults, _) in BINDINGS {
            let texts: Vec<String> = changed
                .get(name)
                .cloned()
                .unwrap_or_else(|| defaults.iter().map(|&s| s.to_owned()).collect());
            for text in texts {
                let sequence: Option<Vec<Key>> = text.split_whitespace().map(parse_key).collect();
                let sequence = sequence
                    .filter(|s| (1..=MAX_SEQUENCE).contains(&s.len()))
                    .ok_or_else(|| format!("`{text}` is not a key that `{name}` can have"))?;
                if let Some((_, other)) = out
                    .iter()
                    .find(|(s, _)| s.starts_with(&sequence) || sequence.starts_with(s))
                {
                    return Err(format!("`{text}` is bound to `{name}` and to {other:?}"));
                }
                out.push((sequence, action));
            }
        }
        if !out
            .iter()
            .any(|(_, a)| *a == Action::Quit || *a == Action::Back)
        {
            return Err("no key is left to quit with".to_owned());
        }
        Ok(Self(out))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Mode {
    Table,
    Detail,
    Help,
    /// Typing a search text.
    Search(String),
    /// Typing a file name.
    Export(String),
}

#[derive(Debug)]
struct View<'a> {
    records: Vec<Value>,
    columns: Vec<String>,
    keys: &'a Keys,
    pending: Vec<Key>,
    mode: Mode,
    filter: String,
    /// Column and whether it is descending.
    sort: Option<(usize, bool)>,
    /// Indices into `records`, filtered and sorted.
    shown: Vec<usize>,
    row: usize,
    column: usize,
    top: usize,
    /// First line of the detail and help pages.
    scroll: usize,
    /// Rows that fit, from the last drawing.
    page: usize,
    marked: BTreeSet<usize>,
    exported: Option<Vec<Value>>,
    status: String,
    done: bool,
    /// Where an export may go.
    roots: Vec<PathBuf>,
}

impl<'a> View<'a> {
    fn new(records: Vec<Value>, columns: &[&str], keys: &'a Keys, roots: Vec<PathBuf>) -> Self {
        let mut v = Self {
            records,
            columns: columns.iter().map(|&c| c.to_owned()).collect(),
            keys,
            pending: Vec::new(),
            mode: Mode::Table,
            filter: String::new(),
            sort: None,
            shown: Vec::new(),
            row: 0,
            column: 0,
            top: 0,
            scroll: 0,
            page: 1,
            marked: BTreeSet::new(),
            exported: None,
            status: String::new(),
            done: false,
            roots,
        };
        v.arrange();
        v
    }

    fn text(&self, record: usize, column: usize) -> String {
        let name = self.columns.get(column).map(String::as_str);
        cell(
            self.records
                .get(record)
                .and_then(|r| r.get(name.unwrap_or_default())),
        )
    }

    /// Filter and sort again, staying on the same record when it is still
    /// there.
    fn arrange(&mut self) {
        let current = self.shown.get(self.row).copied();
        let wanted = self.filter.to_lowercase();
        let mut shown: Vec<usize> = (0..self.records.len())
            .filter(|&r| {
                wanted.is_empty()
                    || (0..self.columns.len())
                        .map(|c| self.text(r, c))
                        .collect::<Vec<_>>()
                        .join(" ")
                        .to_lowercase()
                        .contains(&wanted)
            })
            .collect();
        if let Some((column, descending)) = self.sort {
            shown.sort_by_cached_key(|&r| self.text(r, column).to_lowercase());
            if descending {
                shown.reverse();
            }
        }
        self.row = shown.iter().position(|r| Some(*r) == current).unwrap_or(0);
        self.shown = shown;
    }

    fn key(&mut self, event: KeyEvent) {
        let key = pressed(event);
        if matches!(self.mode, Mode::Search(_) | Mode::Export(_)) {
            self.type_key(key);
            return;
        }
        self.status.clear();
        self.pending.push(key);
        let find = |sequence: &[Key]| self.keys.0.iter().find(|(s, _)| s == sequence);
        if let Some((_, action)) = find(&self.pending) {
            let action = *action;
            self.pending.clear();
            self.act(action);
        } else if !self
            .keys
            .0
            .iter()
            .any(|(s, _)| s.starts_with(&self.pending))
        {
            // Not a sequence after all: the last key counts by itself.
            let restart = self.pending.len() > 1;
            self.pending.clear();
            if restart {
                self.key(event);
            }
        }
    }

    fn type_key(&mut self, key: Key) {
        let (Mode::Search(input) | Mode::Export(input)) = &mut self.mode else {
            return;
        };
        match key {
            (KeyCode::Char('c'), KeyModifiers::CONTROL) | (KeyCode::Esc, _) => {
                self.mode = Mode::Table;
            }
            (KeyCode::Backspace, _) => {
                input.pop();
            }
            (KeyCode::Char(c), KeyModifiers::NONE)
                if !c.is_control() && input.len() < MAX_INPUT =>
            {
                input.push(c);
            }
            (KeyCode::Enter, _) => match std::mem::replace(&mut self.mode, Mode::Table) {
                Mode::Search(text) => {
                    self.filter = text;
                    self.arrange();
                    self.status = format!("{} of {} rows", self.shown.len(), self.records.len());
                }
                Mode::Export(name) if !name.is_empty() => self.export(&name),
                _ => {}
            },
            _ => {}
        }
    }

    fn step(&mut self, by: isize) {
        if matches!(self.mode, Mode::Table) {
            let last = self.shown.len().saturating_sub(1);
            self.row = self.row.saturating_add_signed(by).min(last);
        } else {
            // Bounded by the page's length when it is drawn.
            self.scroll = self.scroll.saturating_add_signed(by);
        }
    }

    /// Move through the rows left by a search, past the end to the start.
    fn wrap(&mut self, forward: bool) {
        if let Some(last) = self.shown.len().checked_sub(1) {
            self.row = match (forward, self.row) {
                (true, r) if r >= last => 0,
                (true, r) => r + 1,
                (false, 0) => last,
                (false, r) => r - 1,
            };
        }
    }

    fn act(&mut self, action: Action) {
        let page = isize::try_from(self.page.max(1)).unwrap_or(1);
        let columns = self.columns.len().max(1);
        let table = self.mode == Mode::Table;
        match action {
            Action::Up => self.step(-1),
            Action::Down => self.step(1),
            Action::PageUp => self.step(-page),
            Action::PageDown => self.step(page),
            Action::Top => self.step(isize::MIN),
            Action::Bottom => self.step(isize::MAX),
            Action::Left => self.column = self.column.saturating_sub(1),
            Action::Right => self.column = (self.column + 1).min(columns - 1),
            Action::Focus => self.column = (self.column + 1) % columns,
            Action::Next => self.wrap(true),
            Action::Previous => self.wrap(false),
            Action::Open if table && !self.shown.is_empty() => self.open(Mode::Detail),
            Action::Open => self.mode = Mode::Table,
            Action::Help if self.mode == Mode::Help => self.mode = Mode::Table,
            Action::Help => self.open(Mode::Help),
            Action::Mark => {
                if let Some(&r) = self.shown.get(self.row) {
                    if !self.marked.remove(&r) {
                        self.marked.insert(r);
                    }
                }
            }
            Action::Search => self.mode = Mode::Search(String::new()),
            Action::Export => self.mode = Mode::Export(String::new()),
            Action::Sort => {
                self.sort = match self.sort {
                    Some((c, false)) if c == self.column => Some((c, true)),
                    Some((c, true)) if c == self.column => None,
                    _ => Some((self.column, false)),
                };
                self.arrange();
            }
            Action::Back if !table => self.mode = Mode::Table,
            Action::Back if !self.filter.is_empty() => {
                self.filter.clear();
                self.arrange();
            }
            Action::Back | Action::Quit => self.done = true,
        }
    }

    fn open(&mut self, mode: Mode) {
        self.scroll = 0;
        self.mode = mode;
    }

    fn rows(&self) -> Vec<Value> {
        self.shown
            .iter()
            .filter_map(|&r| self.records.get(r).cloned())
            .collect()
    }

    fn export(&mut self, name: &str) {
        let rows = self.rows();
        self.status = match export(name, &rows, &self.roots) {
            Ok(path) => {
                self.exported = Some(rows);
                format!("wrote `{}`", path.display())
            }
            Err(e) => format!("[ERROR] nothing written: {e}"),
        };
    }

    /// Marked rows, or else the exported ones.
    fn picked(self) -> Option<Vec<Value>> {
        if self.marked.is_empty() {
            self.exported
        } else {
            let marked = &self.marked;
            let rows = self.records.iter().enumerate();
            Some(
                rows.filter(|(i, _)| marked.contains(i))
                    .map(|(_, r)| r.clone())
                    .collect(),
            )
        }
    }

    fn draw(&mut self, f: &mut Frame) {
        let base = canvas();
        f.render_widget(Block::new().style(base), f.area());
        let [title, body, foot] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .areas(f.area());

        let mut head = format!("{}  {} rows", env!("CARGO_PKG_NAME"), self.shown.len());
        if !self.filter.is_empty() {
            let _ = write!(head, "  containing `{}`", clean(&self.filter));
        }
        if !self.marked.is_empty() {
            let _ = write!(head, "  {} marked", self.marked.len());
        }
        f.render_widget(Paragraph::new(head).style(bold(Role::Accent)), title);

        let height = usize::from(body.height);
        let lines = match self.mode {
            Mode::Detail => self.page_lines(self.detail(), height),
            Mode::Help => self.page_lines(self.help(), height),
            _ => self.table(height),
        };
        f.render_widget(Paragraph::new(lines), body);

        let (text, style) = match &self.mode {
            Mode::Search(t) => (format!("search: {}_", clean(t)), color(Role::Focus)),
            Mode::Export(t) => (
                format!("new file, Enter to write, Esc to cancel: {}_", clean(t)),
                color(Role::Focus),
            ),
            _ if self.status.starts_with("[ERROR]") => (clean(&self.status), bold(Role::Error)),
            _ if !self.status.is_empty() => (clean(&self.status), color(Role::Success)),
            _ => (
                "Enter details  / search  s sort  Space mark  e export  ? help  q quit".to_owned(),
                color(Role::Structure),
            ),
        };
        f.render_widget(Paragraph::new(text).style(style), foot);
    }

    fn page_lines(&mut self, lines: Vec<Line<'static>>, height: usize) -> Vec<Line<'static>> {
        self.page = height;
        self.scroll = self.scroll.min(lines.len().saturating_sub(height));
        lines.into_iter().skip(self.scroll).take(height).collect()
    }

    fn detail(&self) -> Vec<Line<'static>> {
        let record = self
            .shown
            .get(self.row)
            .and_then(|&r| self.records.get(r))
            .and_then(Value::as_object);
        record
            .into_iter()
            .flatten()
            .map(|(k, v)| {
                Line::from(vec![
                    Span::styled(format!("{k}: "), color(Role::Structure)),
                    Span::styled(cell(Some(v)), color(Role::Foreground)),
                ])
            })
            .collect()
    }

    fn help(&self) -> Vec<Line<'static>> {
        BINDINGS
            .iter()
            .map(|(action, _, _, about)| {
                let bound = self.keys.0.iter().filter(|(_, a)| a == action);
                let keys: Vec<String> = bound.map(|(s, _)| sequence_text(s)).collect();
                Line::from(vec![
                    Span::styled(pad(&keys.join(", "), 24), color(Role::Accent)),
                    Span::styled((*about).to_owned(), color(Role::Foreground)),
                ])
            })
            .collect()
    }

    fn table(&mut self, height: usize) -> Vec<Line<'static>> {
        // One line is the header.
        self.page = height.saturating_sub(1).max(1);
        if self.row < self.top {
            self.top = self.row;
        } else if self.row >= self.top.saturating_add(self.page) {
            self.top = (self.row + 1).saturating_sub(self.page);
        }
        let widths: Vec<usize> = (0..self.columns.len())
            .map(|c| {
                self.shown
                    .iter()
                    .map(|&r| self.text(r, c).width())
                    // Room for the sort word after the name.
                    .fold(self.columns[c].width() + 5, usize::max)
            })
            .collect();
        let mut head = vec![Span::raw("    ")];
        for (c, name) in self.columns.iter().enumerate() {
            let order = match self.sort {
                Some((s, false)) if s == c => " up",
                Some((s, true)) if s == c => " down",
                _ => "",
            };
            let mut style = bold(Role::Structure);
            if c == self.column {
                style = style.add_modifier(Modifier::UNDERLINED);
            }
            head.push(Span::styled(format!("{name}{order}"), style));
            let used = name.width() + order.width();
            head.push(Span::raw(" ".repeat((widths[c] + 2).saturating_sub(used))));
        }
        let mut lines = vec![Line::from(head)];
        for (i, &r) in self.shown.iter().enumerate().skip(self.top).take(self.page) {
            let current = i == self.row;
            // A sign as well as a colour.
            let sign = match (current, self.marked.contains(&r)) {
                (true, true) => "> * ",
                (true, false) => ">   ",
                (false, true) => "  * ",
                (false, false) => "    ",
            };
            let mut spans = vec![Span::styled(sign, bold(Role::Focus))];
            for (c, w) in widths.iter().enumerate() {
                let text = self.text(r, c);
                let style = if current {
                    bold(Role::Focus)
                } else {
                    color(role(&text))
                };
                spans.push(Span::styled(pad(&text, w + 2), style));
            }
            lines.push(Line::from(spans));
        }
        lines
    }
}

fn sequence_text(sequence: &[Key]) -> String {
    let one = |(code, mods): &Key| {
        let mut text = String::new();
        for (m, name) in [
            (KeyModifiers::CONTROL, "Ctrl+"),
            (KeyModifiers::ALT, "Alt+"),
            (KeyModifiers::SHIFT, "Shift+"),
        ] {
            if mods.contains(m) {
                text.push_str(name);
            }
        }
        match code {
            KeyCode::Char(' ') => text.push_str("Space"),
            KeyCode::Char(c) => text.push(*c),
            other => text.push_str(&other.to_string()),
        }
        text
    };
    sequence.iter().map(one).collect()
}

/// A role as a colour this terminal can show; without colour the terminal's
/// own.
fn color(role: Role) -> Style {
    let t = theme::active();
    let fg = match (t.rgb(role), t.depth) {
        (Some((r, g, b)), Depth::True) => Color::Rgb(r, g, b),
        (Some(rgb), Depth::Indexed) => Color::Indexed(theme::nearest_256(rgb)),
        // `steelbore-mono`: emphasis comes from `bold` and the signs.
        (None, _) => return Style::new(),
        (Some(_), Depth::Basic) => match role {
            Role::Error => Color::Red,
            Role::Warning => Color::Yellow,
            Role::Success | Role::Focus => Color::Green,
            Role::Structure => Color::Blue,
            Role::Accent => Color::White,
            Role::Background | Role::Foreground => Color::Reset,
        },
    };
    Style::new().fg(fg)
}

fn bold(role: Role) -> Style {
    color(role).add_modifier(Modifier::BOLD)
}

fn canvas() -> Style {
    match theme::active().canvas() {
        Some((r, g, b)) => color(Role::Foreground).bg(Color::Rgb(r, g, b)),
        None => color(Role::Foreground),
    }
}

/// Write `rows` to a new file under one of `roots`, links resolved. An
/// existing file is never written over.
fn export(name: &str, rows: &[Value], roots: &[PathBuf]) -> Result<PathBuf, String> {
    let path = Path::new(name);
    let file = path.file_name().ok_or("that is not a file name")?;
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let dir = dir.canonicalize().map_err(|e| e.to_string())?;
    if !roots.iter().any(|r| dir.starts_with(r)) {
        return Err("the file must be in your home or the current directory".to_owned());
    }
    let path = dir.join(file);
    let text = serde_json::to_string(&Response::new(rows, false)).map_err(|e| e.to_string())?;
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    writeln!(f, "{text}").map_err(|e| e.to_string())?;
    Ok(path)
}

fn leave() {
    let _ = disable_raw_mode();
    let _ = execute!(io::stderr(), LeaveAlternateScreen, cursor::Show);
}

/// Restores the terminal however the view ends, a panic included.
struct Screen;

impl Drop for Screen {
    fn drop(&mut self) {
        leave();
    }
}

/// Ctrl+C is a key in raw mode; these come from outside.
fn restore_on_signal() -> io::Result<()> {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    let mut signals = signal_hook::iterator::Signals::new([SIGHUP, SIGINT, SIGTERM])?;
    std::thread::Builder::new()
        .name("signals".to_owned())
        .spawn(move || {
            if let Some(signal) = signals.forever().next() {
                leave();
                let _ = signal_hook::low_level::emulate_default_handler(signal);
            }
        })?;
    Ok(())
}

/// Show `records` until the user quits. Returns the rows they marked or
/// exported, if any. The caller has checked that this is a terminal.
pub fn run(records: Vec<Value>, columns: &[&str], keys: &Keys) -> io::Result<Option<Vec<Value>>> {
    let roots = [
        std::env::current_dir().ok(),
        crate::config::env_path("HOME"),
    ]
    .into_iter()
    .flatten()
    .filter_map(|p| p.canonicalize().ok())
    .collect();
    let mut view = View::new(records, columns, keys, roots);
    restore_on_signal()?;
    enable_raw_mode()?;
    let screen = Screen;
    execute!(io::stderr(), EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stderr()))?;
    while !view.done {
        terminal.draw(|f| view.draw(f))?;
        match event::read()? {
            Event::Key(k) if k.kind != KeyEventKind::Release => view.key(k),
            _ => {}
        }
    }
    drop(screen);
    Ok(view.picked())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use serde_json::json;

    fn records() -> Vec<Value> {
        ["Ptyxis", "ZCode", "Mail\u{1b}[31m"]
            .iter()
            .enumerate()
            .map(|(i, n)| json!({ "name": n, "id": format!("{i}.desktop"), "path": "/p" }))
            .collect()
    }

    fn press(v: &mut View, keys: &str) {
        for k in keys.split(' ') {
            let (code, mods) = parse_key(k).unwrap();
            v.key(KeyEvent::new(code, mods));
        }
    }

    fn screen(v: &mut View) -> String {
        let mut t = Terminal::new(TestBackend::new(80, 24)).unwrap();
        t.draw(|f| v.draw(f)).unwrap();
        t.backend().to_string()
    }

    fn with_view(test: impl FnOnce(&mut View)) {
        let keys = Keys::new(&BTreeMap::new()).unwrap();
        test(&mut View::new(
            records(),
            &["name", "id"],
            &keys,
            Vec::new(),
        ));
    }

    #[test]
    fn cua_and_vim_keys_move_alike() {
        with_view(|v| {
            for (down, up) in [("down", "up"), ("j", "k")] {
                press(v, down);
                assert_eq!(v.row, 1);
                press(v, up);
                assert_eq!(v.row, 0);
            }
            press(v, "G");
            assert_eq!(v.row, 2);
            press(v, "g g");
            assert_eq!(v.row, 0);
            press(v, "end home tab");
            assert_eq!((v.row, v.column), (0, 1));
            // A sequence that comes to nothing still counts its last key.
            press(v, "g j");
            assert_eq!(v.row, 1);
            press(v, ": q");
            assert!(v.done);
        });
    }

    #[test]
    fn search_sort_and_detail() {
        with_view(|v| {
            press(v, "s");
            assert_eq!(v.shown, [2, 0, 1]);
            press(v, "s");
            assert_eq!(v.shown, [1, 0, 2]);
            press(v, "s");
            assert_eq!(v.shown, [0, 1, 2]);
            press(v, "/ z c enter");
            assert_eq!(v.shown, [1]);
            press(v, "enter");
            // Fields the table leaves out are here.
            assert!(screen(v).contains("path: /p"));
            press(v, "esc");
            assert_eq!(v.mode, Mode::Table);
            press(v, "esc");
            assert_eq!(v.shown.len(), 3);
            press(v, "esc");
            assert!(v.done);
        });
    }

    #[test]
    fn marked_rows_are_returned() {
        let keys = Keys::new(&BTreeMap::new()).unwrap();
        let view = || View::new(records(), &["name"], &keys, Vec::new());
        assert_eq!(view().picked(), None);
        let mut v = view();
        press(&mut v, "j space");
        assert_eq!(v.picked().unwrap()[0]["name"], "ZCode");
    }

    #[test]
    fn the_screen_shows_no_escape_from_a_name_and_marks_the_row() {
        with_view(|v| {
            let s = screen(v);
            assert!(s.contains(">   Ptyxis"));
            assert!(!s.contains('\u{1b}'));
            press(v, "?");
            assert!(screen(v).contains("Ctrl+c"));
        });
    }

    #[test]
    fn no_rows_is_not_a_crash() {
        let keys = Keys::new(&BTreeMap::new()).unwrap();
        let mut v = View::new(Vec::new(), &["name"], &keys, Vec::new());
        press(&mut v, "j k G n N enter space s end pagedown pageup");
        screen(&mut v);
        assert_eq!(v.row, 0);
    }

    #[test]
    fn keys_can_be_changed_but_not_to_nonsense() {
        let bind = |action: &str, keys: &[&str]| {
            let keys = keys.iter().map(|&k| k.to_owned()).collect();
            Keys::new(&BTreeMap::from([(action.to_owned(), keys)]))
        };
        let keys = bind("down", &["ctrl+n"]).unwrap();
        let mut v = View::new(records(), &["name"], &keys, Vec::new());
        press(&mut v, "j");
        assert_eq!(v.row, 0);
        press(&mut v, "ctrl+n");
        assert_eq!(v.row, 1);
        // Insert and Caps Lock are the screen reader's.
        for bad in ["insert", "capslock", "", "k"] {
            assert!(bind("down", &[bad]).is_err(), "{bad:?}");
        }
        assert!(bind("fly", &["x"]).is_err());
    }

    #[test]
    fn an_export_stays_in_its_place_and_overwrites_nothing() {
        let root = std::env::temp_dir().join(format!("menu-export-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let roots = [root.clone()];
        let name = root.join("a.json").display().to_string();
        export(&name, &records(), &roots).unwrap();
        let v: Value = serde_json::from_slice(&std::fs::read(&name).unwrap()).unwrap();
        assert_eq!(v["data"].as_array().unwrap().len(), 3);
        assert!(export(&name, &[], &roots).is_err());
        assert!(export("/etc/a.json", &[], &roots).is_err());
        let up = root.join("../b.json").display().to_string();
        assert!(export(&up, &[], &roots).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
