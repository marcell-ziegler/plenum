use std::{collections::VecDeque, env, fs, path::PathBuf};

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
    /// Current input buffer
    input: String,
    /// Optional user-facing message (errors/help)
    message: Option<String>,
    /// Path to the state file
    state_file: PathBuf,
    /// Are we in free-text input mode?
    text_mode: bool,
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
            state_file,
            text_mode: false,
        })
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
        } else {
            "Space: Next    t: Text input    c: Clear    Backspace: edit input    q/Esc/Ctrl-C: Quit".to_string()
        };
        let help = Paragraph::new(footer_text);
        frame.render_widget(help, left[2]);

        // Right side: large current display (ASCII/block art for numbers, centered Paragraph for text)
        let right_area = columns[1];
        if let Some(front) = self.queue.front() {
            match front {
                Entry::Number(n) => {
                    let big = make_big_display(&n.to_string(), right_area.height.saturating_sub(2));
                    let current_para = Paragraph::new(big)
                        .block(Block::default().borders(Borders::ALL).title("Current"))
                        .style(
                            Style::default()
                                .fg(Color::Yellow)
                                .add_modifier(Modifier::BOLD),
                        )
                        .alignment(Alignment::Center);
                    frame.render_widget(current_para, right_area);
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
                    frame.render_widget(current_para, right_area);
                }
            }
        } else {
            let big = make_big_display("-", right_area.height.saturating_sub(2));
            let current_para = Paragraph::new(big)
                .block(Block::default().borders(Borders::ALL).title("Current"))
                .style(
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                )
                .alignment(Alignment::Center);
            frame.render_widget(current_para, right_area);
        }
    }

    /// Reads the crossterm events and updates the state of [`App`].
    fn handle_crossterm_events(&mut self) -> color_eyre::Result<()> {
        match event::read()? {
            // it's important to check KeyEventKind::Press to avoid handling key release events
            Event::Key(key) if key.kind == KeyEventKind::Press => self.on_key_event(key),
            Event::Mouse(_) => {}
            Event::Resize(_, _) => {}
            _ => {}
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
                        let txt = self.input.trim().to_string();
                        self.queue.push_back(Entry::Text(txt));
                        self.input.clear();
                        self.text_mode = false;
                        if let Err(e) = self.save_queue() {
                            self.message = Some(format!("Failed to save queue: {}", e));
                        }
                    } else {
                        self.message = Some("Empty name, not added".to_string());
                        self.input.clear();
                        self.text_mode = false;
                    }
                }
                KeyCode::Esc => {
                    // cancel text mode
                    self.input.clear();
                    self.text_mode = false;
                }
                _ => {}
            }
            return;
        }

        // Normal (numeric) mode
        match key.code {
            KeyCode::Char(c) => match c {
                ' ' => self.advance(),
                'c' | 'C' => self.clear_queue(),
                't' | 'T' => {
                    self.text_mode = true;
                    self.input.clear();
                    // Don't stash the text-mode hint in `message` — the renderer shows a text-mode hint
                    // while `text_mode` is true. This ensures the footer will revert when text mode ends.
                    self.message = None;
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
                            self.queue.push_back(Entry::Number(n));
                            self.input.clear();
                            if let Err(e) = self.save_queue() {
                                self.message = Some(format!("Failed to save queue: {}", e));
                            }
                        }
                        Err(_) => {
                            self.message = Some(format!("Invalid number: {}", self.input));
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
            if let Err(e) = self.save_queue() {
                self.message = Some(format!("Failed to save queue: {}", e));
            }
        } else {
            self.message = Some("Queue is empty".to_string());
        }
    }

    fn clear_queue(&mut self) {
        self.queue.clear();
        if let Err(e) = self.save_queue() {
            self.message = Some(format!("Failed to save queue: {}", e));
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
