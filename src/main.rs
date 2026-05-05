use std::{
    collections::VecDeque,
    env, fs,
    path::PathBuf,
    time::{Duration, Instant},
};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{
    DefaultTerminal, Frame,
    layout::{Alignment, Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, List, ListItem, Paragraph, Wrap},
};
use serde::{Deserialize, Serialize};

fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;
    let terminal = ratatui::init();
    let result = App::new()?.run(terminal);
    ratatui::restore();
    result
}

/// An entry in the queue: either a number (default) or a free-text name.
#[derive(Debug, Clone, Serialize, Deserialize)]
enum Entry {
    Number(u64),
    Text(String),
}

/// The main application which holds the state and logic of the application.
#[derive(Debug)]
pub struct App {
    /// Is the application running?
    running: bool,
    /// FIFO queue of entries
    queue: VecDeque<Entry>,
    /// Current input buffer (for adding speakers)
    input: String,
    /// Optional user-facing message (errors/help)
    message: Option<String>,
    /// When the message expires (transient messages). None => no expiry
    message_expires: Option<Instant>,
    /// Path to the state file
    state_file: PathBuf,
    /// Are we in free-text input mode?
    text_mode: bool,

    // Timer state
    /// Configured speaker time (None = disabled)
    timer_config: Option<Duration>,
    /// Are we in timer-setting mode?
    timer_setting: bool,
    /// Buffer used while setting the timer (e.g. "05:00")
    timer_input: String,
    /// When the current speaker's timer started
    timer_start: Option<Instant>,
    /// Base instant used for blinking calculations
    blink_base: Instant,
}

impl App {
    /// Construct a new instance of [`App`]. Loads persistent state if available.
    pub fn new() -> color_eyre::Result<Self> {
        let state_file = Self::make_state_file()?;
        let queue = Self::load_queue(&state_file)?;
        Ok(Self {
            running: false,
            queue,
            input: String::new(),
            message: None,
            message_expires: None,
            state_file,
            text_mode: false,
            timer_config: None,
            timer_setting: false,
            timer_input: String::new(),
            timer_start: None,
            blink_base: Instant::now(),
        })
    }

    /// Helper to set a transient message with a default TTL (5s)
    fn set_message(&mut self, msg: impl Into<String>) {
        self.message = Some(msg.into());
        self.message_expires = Some(Instant::now() + Duration::from_secs(5));
    }

    /// Clear the current message immediately
    fn clear_message(&mut self) {
        self.message = None;
        self.message_expires = None;
    }

    /// Determine the state file location using $XDG_STATE_HOME or fallback to $HOME/.local/state
    fn make_state_file() -> color_eyre::Result<PathBuf> {
        // Determine base state directory
        let base = if let Some(x) = env::var_os("XDG_STATE_HOME") {
            PathBuf::from(x)
        } else if let Some(home) = env::var_os("HOME") {
            PathBuf::from(home).join(".local").join("state")
        } else {
            // Last resort: use system temp dir
            std::env::temp_dir()
        };

        let app_dir = base.join("plenum");
        if !app_dir.exists() {
            fs::create_dir_all(&app_dir)?;
        }

        Ok(app_dir.join("queue.json"))
    }

    fn load_queue(path: &PathBuf) -> color_eyre::Result<VecDeque<Entry>> {
        if path.exists() {
            let s = fs::read_to_string(path)?;
            let v: Vec<Entry> = serde_json::from_str(&s)?;
            Ok(VecDeque::from(v))
        } else {
            Ok(VecDeque::new())
        }
    }

    fn save_queue(&self) -> color_eyre::Result<()> {
        let v: Vec<Entry> = self.queue.iter().cloned().collect();
        let json = serde_json::to_string(&v)?;
        fs::write(&self.state_file, json)?;
        Ok(())
    }

    /// Run the application's main loop.
    pub fn run(mut self, mut terminal: DefaultTerminal) -> color_eyre::Result<()> {
        self.running = true;
        while self.running {
            terminal.draw(|frame| self.render(frame))?;
            self.handle_crossterm_events()?;
        }
        Ok(())
    }

    /// Renders the user interface.
    fn render(&mut self, frame: &mut Frame) {
        // expire transient messages when appropriate
        if let Some(exp) = self.message_expires {
            if Instant::now() >= exp {
                self.clear_message();
            }
        }

        let area = frame.area();

        let columns = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(70), Constraint::Percentage(30)])
            .split(area);

        // Left side: queue list, input, help
        let left = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(3),
                Constraint::Length(3),
                Constraint::Length(1),
            ])
            .split(columns[0]);

        // Build list items
        let items: Vec<ListItem> = self
            .queue
            .iter()
            .enumerate()
            .map(|(i, entry)| {
                let label = match entry {
                    Entry::Number(n) => n.to_string(),
                    Entry::Text(t) => t.clone(),
                };
                let text = if i == 0 {
                    format!("▶ {}. {}", i + 1, label)
                } else {
                    format!("{}. {}", i + 1, label)
                };
                ListItem::new(text)
            })
            .collect();

        let list = List::new(items).block(Block::default().borders(Borders::ALL).title("Queue"));
        frame.render_widget(list, left[0]);

        // Input box (title adapts to text mode)
        let input_title = if self.text_mode {
            "Add speaker (text mode)"
        } else {
            "Add speaker (type number + Enter)"
        };

        let input = Paragraph::new(format!("> {}", self.input))
            .block(Block::default().borders(Borders::ALL).title(input_title))
            .wrap(Wrap { trim: true });
        frame.render_widget(input, left[1]);

        // Footer/help line: prefer showing a message if present, otherwise context help
        let footer_text = if let Some(msg) = &self.message {
            msg.clone()
        } else if self.text_mode {
            "Text mode: type name + Enter (Esc to cancel)".to_string()
        } else if self.timer_setting {
            "Timer set mode: type MM:SS (or 'none') + Enter, Esc to cancel".to_string()
        } else {
            "Space: Next    t: Text input    s: Set timer    c: Clear    Backspace: edit input    q/Esc/Ctrl-C: Quit".to_string()
        };
        let help = Paragraph::new(footer_text);
        frame.render_widget(help, left[2]);

        // Right side: split into large current display (top) and timer (bottom)
        let right = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(7), Constraint::Length(3)])
            .split(columns[1]);

        let right_top = right[0];
        let right_bottom = right[1];

        // Current display
        if let Some(front) = self.queue.front() {
            match front {
                Entry::Number(n) => {
                    let big = make_big_display(&n.to_string(), right_top.height.saturating_sub(2));
                    let current_para = Paragraph::new(big)
                        .block(Block::default().borders(Borders::ALL).title("Current"))
                        .style(
                            Style::default()
                                .fg(Color::Yellow)
                                .add_modifier(Modifier::BOLD),
                        )
                        .alignment(Alignment::Center);
                    frame.render_widget(current_para, right_top);
                }
                Entry::Text(t) => {
                    let current_para = Paragraph::new(t.clone())
                        .block(Block::default().borders(Borders::ALL).title("Current"))
                        .style(
                            Style::default()
                                .fg(Color::Magenta)
                                .add_modifier(Modifier::BOLD),
                        )
                        .alignment(Alignment::Center);
                    frame.render_widget(current_para, right_top);
                }
            }
        } else {
            let big = make_big_display("-", right_top.height.saturating_sub(2));
            let current_para = Paragraph::new(big)
                .block(Block::default().borders(Borders::ALL).title("Current"))
                .style(
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                )
                .alignment(Alignment::Center);
            frame.render_widget(current_para, right_top);
        }

        // Timer display in bottom-right area
        let timer_text;
        let mut timer_style = Style::default().fg(Color::White);

        if self.timer_setting {
            // show the edit buffer
            timer_text = format!("Set: {}", self.timer_input);
            timer_style = Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD);
        } else if self.timer_config.is_none() {
            timer_text = "Timer: Off".to_string();
            timer_style = Style::default().fg(Color::Gray);
        } else {
            // have a configured time
            let config = self.timer_config.unwrap();
            if let Some(start) = self.timer_start {
                let elapsed = Instant::now().saturating_duration_since(start);
                if elapsed >= config {
                    // expired — blink red
                    timer_text = format!("{}", format_duration(Duration::from_secs(0)));
                    let blink_on =
                        (Instant::now().duration_since(self.blink_base).as_millis() / 500) % 2 == 0;
                    if blink_on {
                        timer_style = Style::default().fg(Color::Red).add_modifier(Modifier::BOLD);
                    } else {
                        timer_style = Style::default().fg(Color::White);
                    }
                } else {
                    let remaining = config - elapsed;
                    timer_text = format!("{}", format_duration(remaining));
                    // regular color
                    timer_style = Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD);
                }
            } else {
                // configured but not started yet
                timer_text = format!("Set: {}", format_duration(config));
                timer_style = Style::default().fg(Color::White);
            }
        }

        let timer_para = Paragraph::new(timer_text)
            .block(Block::default().borders(Borders::ALL).title("Timer"))
            .style(timer_style)
            .alignment(Alignment::Center);
        frame.render_widget(timer_para, right_bottom);
    }

    /// Reads the crossterm events and updates the state of [`App`].
    fn handle_crossterm_events(&mut self) -> color_eyre::Result<()> {
        // poll so UI can update (for blinking timer) even when there are no key events
        let timeout = Duration::from_millis(200);
        if event::poll(timeout)? {
            match event::read()? {
                // it's important to check KeyEventKind::Press to avoid handling key release events
                Event::Key(key) if key.kind == KeyEventKind::Press => self.on_key_event(key),
                Event::Mouse(_) => {}
                Event::Resize(_, _) => {}
                _ => {}
            }
        }
        Ok(())
    }

    /// Handles the key events and updates the state of [`App`].
    fn on_key_event(&mut self, key: KeyEvent) {
        // Ctrl-C to quit
        if key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C'))
        {
            self.quit();
            return;
        }

        // Timer-setting mode takes precedence
        if self.timer_setting {
            match key.code {
                KeyCode::Char(c) => {
                    self.timer_input.push(c);
                }
                KeyCode::Backspace => {
                    self.timer_input.pop();
                }
                KeyCode::Enter => {
                    let raw = self.timer_input.trim();
                    if raw.is_empty()
                        || raw.eq_ignore_ascii_case("none")
                        || raw.eq_ignore_ascii_case("off")
                        || raw == "-"
                        || raw == "0"
                    {
                        self.timer_config = None;
                        self.timer_start = None;
                        self.set_message("Timer disabled");
                    } else if let Some(dur) = parse_time_input(raw) {
                        self.timer_config = Some(dur);
                        // if there is a current speaker, start timing immediately
                        if self.queue.front().is_some() {
                            self.timer_start = Some(Instant::now());
                        } else {
                            self.timer_start = None;
                        }
                        self.set_message(format!("Timer set to {}", format_duration(dur)));
                    } else {
                        self.set_message(format!("Invalid timer: {}", raw));
                    }
                    self.timer_setting = false;
                    self.timer_input.clear();
                }
                KeyCode::Esc => {
                    self.timer_setting = false;
                    self.timer_input.clear();
                    // ensure footer reverts to normal hints
                    self.clear_message();
                }
                _ => {}
            }
            return;
        }

        // If we're in free-text mode, accept any chars (including spaces) until Enter or Esc
        if self.text_mode {
            match key.code {
                KeyCode::Char(c) => {
                    self.input.push(c);
                }
                KeyCode::Backspace => {
                    self.input.pop();
                }
                KeyCode::Enter => {
                    if !self.input.trim().is_empty() {
                        let was_empty = self.queue.is_empty();
                        let txt = self.input.trim().to_string();
                        self.queue.push_back(Entry::Text(txt));
                        self.input.clear();
                        self.text_mode = false;
                        if let Err(e) = self.save_queue() {
                            self.set_message(format!("Failed to save queue: {}", e));
                        } else if was_empty {
                            // start timer for first item if configured
                            if self.timer_config.is_some() {
                                self.timer_start = Some(Instant::now());
                            }
                        }
                    } else {
                        self.set_message("Empty name, not added");
                        self.input.clear();
                        self.text_mode = false;
                    }
                }
                KeyCode::Esc => {
                    // cancel text mode
                    self.input.clear();
                    self.text_mode = false;
                    self.clear_message();
                }
                _ => {}
            }
            return;
        }

        // Normal (numeric) mode
        match key.code {
            KeyCode::Char(c) => match c {
                ' ' => {
                    self.advance();
                }
                'c' | 'C' => self.clear_queue(),
                't' | 'T' => {
                    self.text_mode = true;
                    self.input.clear();
                    // ensure footer shows text-mode hint
                    self.clear_message();
                }
                's' | 'S' => {
                    self.timer_setting = true;
                    // prefill with current config when present
                    if let Some(cfg) = self.timer_config {
                        self.timer_input = format_duration(cfg);
                    } else {
                        self.timer_input.clear();
                    }
                    self.clear_message();
                }
                'q' | 'Q' => self.quit(),
                d if d.is_ascii_digit() => self.input.push(d),
                _ => {}
            },
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Enter => {
                if !self.input.trim().is_empty() {
                    match self.input.trim().parse::<u64>() {
                        Ok(n) => {
                            let was_empty = self.queue.is_empty();
                            self.queue.push_back(Entry::Number(n));
                            self.input.clear();
                            if let Err(e) = self.save_queue() {
                                self.set_message(format!("Failed to save queue: {}", e));
                            } else if was_empty {
                                if self.timer_config.is_some() {
                                    self.timer_start = Some(Instant::now());
                                }
                            }
                        }
                        Err(_) => {
                            self.set_message(format!("Invalid number: {}", self.input));
                            self.input.clear();
                        }
                    }
                }
            }
            KeyCode::Esc => self.quit(),
            _ => {}
        }
    }

    fn advance(&mut self) {
        if self.queue.pop_front().is_some() {
            // reset timer for the new current speaker if any
            if self.timer_config.is_some() && self.queue.front().is_some() {
                self.timer_start = Some(Instant::now());
            } else {
                self.timer_start = None;
            }

            if let Err(e) = self.save_queue() {
                self.set_message(format!("Failed to save queue: {}", e));
            }
        } else {
            self.set_message("Queue is empty");
            self.timer_start = None;
        }
    }

    fn clear_queue(&mut self) {
        self.queue.clear();
        self.timer_start = None;
        if let Err(e) = self.save_queue() {
            self.set_message(format!("Failed to save queue: {}", e));
        }
    }

    /// Set running to false to quit the application.
    fn quit(&mut self) {
        self.running = false;
    }
}

// Big digit definitions (7 rows each)
const BIG_DIGITS: [[&str; 7]; 10] = [
    [
        " ███ ",
        "█   █",
        "█   █",
        "█   █",
        "█   █",
        "█   █",
        " ███ ",
    ], //0
    [
        "  █  ",
        " ██  ",
        "  █  ",
        "  █  ",
        "  █  ",
        "  █  ",
        " ███ ",
    ], //1
    [
        " ███ ",
        "█   █",
        "    █",
        "   █ ",
        "  █  ",
        " █   ",
        "█████",
    ], //2
    [
        " ███ ",
        "█   █",
        "    █",
        "  ██ ",
        "    █",
        "█   █",
        " ███ ",
    ], //3
    [
        "   █ ",
        "  ██ ",
        " █ █ ",
        "█  █ ",
        "█████",
        "   █ ",
        "   █ ",
    ], //4
    [
        "█████",
        "█    ",
        "█    ",
        "████ ",
        "    █",
        "█   █",
        " ███ ",
    ], //5
    [
        " ███ ",
        "█   █",
        "█    ",
        "████ ",
        "█   █",
        "█   █",
        " ███ ",
    ], //6
    [
        "█████",
        "    █",
        "   █ ",
        "  █  ",
        " █   ",
        " █   ",
        " █   ",
    ], //7
    [
        " ███ ",
        "█   █",
        "█   █",
        " ███ ",
        "█   █",
        "█   █",
        " ███ ",
    ], //8
    [
        " ███ ",
        "█   █",
        "█   █",
        " ████",
        "    █",
        "█   █",
        " ███ ",
    ], //9
];

const DASH: [&str; 7] = [
    "     ",
    "     ",
    "     ",
    "█████",
    "     ",
    "     ",
    "     ",
];

/// Create a big ASCII/block display for the provided string of digits.
/// `available_height` should be the content height (excluding borders) where the text will be rendered.
fn make_big_display(s: &str, available_height: u16) -> String {
    let mut glyphs: Vec<&[&str; 7]> = Vec::new();
    for c in s.chars() {
        if let Some(d) = c.to_digit(10) {
            glyphs.push(&BIG_DIGITS[d as usize]);
        } else if c == '-' {
            glyphs.push(&DASH);
        } else {
            glyphs.push(&DASH);
        }
    }

    let rows = 7usize;
    let mut lines = vec![String::new(); rows];
    for r in 0..rows {
        for (i, g) in glyphs.iter().enumerate() {
            if i > 0 {
                lines[r].push(' ');
            }
            lines[r].push_str(g[r]);
        }
    }

    // Vertical centering inside the available area
    let n_lines = lines.len() as u16;
    let top_pad = if available_height > n_lines {
        (available_height - n_lines) / 2
    } else {
        0
    };

    let mut out = String::new();
    for _ in 0..top_pad {
        out.push('\n');
    }
    out.push_str(&lines.join("\n"));
    out
}

/// Parse timer input like "MM:SS" or "SS" into a Duration.
fn parse_time_input(s: &str) -> Option<Duration> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(idx) = s.find(':') {
        let (m_str, rest) = s.split_at(idx);
        let s_str = &rest[1..];
        if let (Ok(m), Ok(sv)) = (m_str.parse::<u64>(), s_str.parse::<u64>()) {
            if sv < 60 {
                return Some(Duration::from_secs(m * 60 + sv));
            }
        }
        return None;
    }
    // no colon: treat as seconds
    if let Ok(sec) = s.parse::<u64>() {
        return Some(Duration::from_secs(sec));
    }
    None
}

fn format_duration(d: Duration) -> String {
    let secs = d.as_secs();
    let mm = secs / 60;
    let ss = secs % 60;
    format!("{:02}:{:02}", mm, ss)
}
