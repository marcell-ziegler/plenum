"""Textual TUI application for the plenum speaker-queue."""

from __future__ import annotations

import time
from collections import deque
from typing import Optional

from rich.text import Text as RichText
from textual.app import App, ComposeResult
from textual.containers import Container, Horizontal, Vertical
from textual.widgets import Digits, Static

from .display import format_duration, parse_time_input
from .storage import Entry, Number, Text, load_queue, save_queue, state_file

MESSAGE_TTL = 5.0  # seconds a transient message stays on screen
TICK = 0.2  # UI refresh interval (also drives the blinking timer)

HELP_LINE = (
    "Space: Next    t: Text input    s: Set timer    c: Clear    "
    "Backspace: edit input    q/Esc/Ctrl-C: Quit"
)


class PlenumApp(App[None]):
    """A FIFO speaker-queue with an optional per-speaker countdown timer."""

    CSS = """
    Screen { background: transparent; }

    #main { height: 1fr; background: transparent; }

    #left { width: 70%; background: transparent; }
    #right { width: 30%; background: transparent; }

    #queue {
        height: 1fr;
        border: solid $foreground;
        background: transparent;
    }
    #input {
        height: 3;
        border: solid $foreground;
        background: transparent;
    }
    #help { height: 1; background: transparent; }

    #current {
        height: 1fr;
        border: solid $foreground;
        background: transparent;
        align: center middle;
    }
    #current-digits { width: auto; color: yellow; }
    #current-text { width: auto; color: magenta; text-style: bold; }

    #timer {
        height: 3;
        border: solid $foreground;
        background: transparent;
        content-align: center middle;
        text-align: center;
    }
    """

    def __init__(self) -> None:
        super().__init__()
        self.state_path = state_file()
        self.queue: deque[Entry] = deque(load_queue(self.state_path))

        self.input = ""
        self.message: Optional[str] = None
        self.message_expires: Optional[float] = None
        self.text_mode = False

        # Timer state
        self.timer_config: Optional[int] = None  # configured duration in seconds
        self.timer_setting = False
        self.timer_input = ""
        self.timer_start: Optional[float] = None
        self.blink_base = time.monotonic()

    # -- composition ---------------------------------------------------------

    def compose(self) -> ComposeResult:
        with Horizontal(id="main"):
            with Vertical(id="left"):
                yield Static(id="queue")
                yield Static(id="input")
                yield Static(id="help")
            with Vertical(id="right"):
                with Container(id="current"):
                    yield Digits("-", id="current-digits")
                    yield Static("", id="current-text")
                yield Static(id="timer")

    def on_mount(self) -> None:
        self.query_one("#queue").border_title = "Queue"
        self.query_one("#current").border_title = "Current"
        self.query_one("#timer").border_title = "Timer"
        self.set_interval(TICK, self._tick)
        self._update_ui()

    # -- persistence helpers -------------------------------------------------

    def _save(self) -> bool:
        """Persist the queue, reporting failures via a transient message."""
        try:
            save_queue(self.state_path, list(self.queue))
            return True
        except OSError as exc:
            self._set_message(f"Failed to save queue: {exc}")
            return False

    # -- message helpers -----------------------------------------------------

    def _set_message(self, msg: str) -> None:
        self.message = msg
        self.message_expires = time.monotonic() + MESSAGE_TTL

    def _clear_message(self) -> None:
        self.message = None
        self.message_expires = None

    # -- periodic tick -------------------------------------------------------

    def _tick(self) -> None:
        if self.message_expires is not None and time.monotonic() >= self.message_expires:
            self._clear_message()
        self._update_ui()

    # -- queue operations ----------------------------------------------------

    def _add_entry(self, entry: Entry) -> None:
        was_empty = not self.queue
        self.queue.append(entry)
        if self._save() and was_empty and self.timer_config is not None:
            self.timer_start = time.monotonic()

    def _advance(self) -> None:
        if self.queue:
            self.queue.popleft()
            if self.timer_config is not None and self.queue:
                self.timer_start = time.monotonic()
            else:
                self.timer_start = None
            self._save()
        else:
            self._set_message("Queue is empty")
            self.timer_start = None

    def _clear_queue(self) -> None:
        self.queue.clear()
        self.timer_start = None
        self._save()

    # -- key handling --------------------------------------------------------

    def on_key(self, event) -> None:  # noqa: ANN001 - Textual Key event
        event.stop()
        event.prevent_default()

        key = event.key
        char = event.character

        # Ctrl-C quits from any mode.
        if key == "ctrl+c":
            self.exit()
            return

        if self.timer_setting:
            self._handle_timer_key(key, char)
        elif self.text_mode:
            self._handle_text_key(key, char)
        else:
            self._handle_normal_key(key, char)

        self._update_ui()

    def _handle_timer_key(self, key: str, char: Optional[str]) -> None:
        if key == "enter":
            raw = self.timer_input.strip()
            if not raw or raw.lower() in ("none", "off") or raw in ("-", "0"):
                self.timer_config = None
                self.timer_start = None
                self._set_message("Timer disabled")
            elif (dur := parse_time_input(raw)) is not None:
                self.timer_config = dur
                self.timer_start = time.monotonic() if self.queue else None
                self._set_message(f"Timer set to {format_duration(dur)}")
            else:
                self._set_message(f"Invalid timer: {raw}")
            self.timer_setting = False
            self.timer_input = ""
        elif key == "escape":
            self.timer_setting = False
            self.timer_input = ""
            self._clear_message()
        elif key == "backspace":
            self.timer_input = self.timer_input[:-1]
        elif char is not None and char.isprintable():
            self.timer_input += char

    def _handle_text_key(self, key: str, char: Optional[str]) -> None:
        if key == "enter":
            name = self.input.strip()
            if name:
                self._add_entry(Text(name))
            else:
                self._set_message("Empty name, not added")
            self.input = ""
            self.text_mode = False
        elif key == "escape":
            self.input = ""
            self.text_mode = False
            self._clear_message()
        elif key == "backspace":
            self.input = self.input[:-1]
        elif char is not None and char.isprintable():
            self.input += char

    def _handle_normal_key(self, key: str, char: Optional[str]) -> None:
        if key == "enter":
            if self.input.strip():
                self._add_entry(Number(int(self.input.strip())))
                self.input = ""
            return
        if key == "backspace":
            self.input = self.input[:-1]
            return
        if key == "escape":
            self.exit()
            return

        if char is None:
            return
        lower = char.lower()
        if char == " ":
            self._advance()
        elif lower == "c":
            self._clear_queue()
        elif lower == "t":
            self.text_mode = True
            self.input = ""
            self._clear_message()
        elif lower == "s":
            self.timer_setting = True
            self.timer_input = (
                format_duration(self.timer_config) if self.timer_config is not None else ""
            )
            self._clear_message()
        elif lower == "q":
            self.exit()
        elif char in "0123456789":
            self.input += char

    # -- rendering -----------------------------------------------------------

    def _update_ui(self) -> None:
        self._render_queue()
        self._render_input()
        self._render_help()
        self._render_current()
        self._render_timer()

    def _render_queue(self) -> None:
        lines = []
        for i, entry in enumerate(self.queue):
            label = str(entry.value)
            prefix = "▶ " if i == 0 else ""
            lines.append(f"{prefix}{i + 1}. {label}")
        self.query_one("#queue", Static).update("\n".join(lines))

    def _render_input(self) -> None:
        widget = self.query_one("#input", Static)
        widget.border_title = (
            "Add speaker (text mode)"
            if self.text_mode
            else "Add speaker (type number + Enter)"
        )
        widget.update(f"> {self.input}")

    def _render_help(self) -> None:
        if self.message is not None:
            text = self.message
        elif self.text_mode:
            text = "Text mode: type name + Enter (Esc to cancel)"
        elif self.timer_setting:
            text = "Timer set mode: type MM:SS (or 'none') + Enter, Esc to cancel"
        else:
            text = HELP_LINE
        self.query_one("#help", Static).update(text)

    def _render_current(self) -> None:
        digits = self.query_one("#current-digits", Digits)
        label = self.query_one("#current-text", Static)
        front = self.queue[0] if self.queue else None
        if isinstance(front, Text):
            label.update(front.value)
            label.display = True
            digits.display = False
        else:
            digits.update(str(front.value) if front is not None else "-")
            digits.display = True
            label.display = False

    def _render_timer(self) -> None:
        widget = self.query_one("#timer", Static)
        if self.timer_setting:
            text, style = f"Set: {self.timer_input}", "bold cyan"
        elif self.timer_config is None:
            text, style = "Timer: Off", "gray"
        elif self.timer_start is not None:
            elapsed = time.monotonic() - self.timer_start
            if elapsed >= self.timer_config:
                text = format_duration(0)
                blink_on = (int((time.monotonic() - self.blink_base) * 1000) // 500) % 2 == 0
                style = "bold red" if blink_on else "white"
            else:
                text = format_duration(self.timer_config - elapsed)
                style = "bold white"
        else:
            text, style = f"Set: {format_duration(self.timer_config)}", "white"
        widget.update(RichText(text, style=style, justify="center"))


def main() -> None:
    PlenumApp().run()


if __name__ == "__main__":
    main()
