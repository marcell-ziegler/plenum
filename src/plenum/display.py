"""Big block-digit rendering and timer parsing/formatting helpers."""

from __future__ import annotations

from typing import Optional

__all__ = ["make_big_display", "parse_time_input", "format_duration"]

# Big digit glyphs, 7 rows each, indexed 0-9.
_BIG_DIGITS: list[list[str]] = [
    [" ███ ", "█   █", "█   █", "█   █", "█   █", "█   █", " ███ "],  # 0
    ["  █  ", " ██  ", "  █  ", "  █  ", "  █  ", "  █  ", " ███ "],  # 1
    [" ███ ", "█   █", "    █", "   █ ", "  █  ", " █   ", "█████"],  # 2
    [" ███ ", "█   █", "    █", "  ██ ", "    █", "█   █", " ███ "],  # 3
    ["   █ ", "  ██ ", " █ █ ", "█  █ ", "█████", "   █ ", "   █ "],  # 4
    ["█████", "█    ", "█    ", "████ ", "    █", "█   █", " ███ "],  # 5
    [" ███ ", "█   █", "█    ", "████ ", "█   █", "█   █", " ███ "],  # 6
    ["█████", "    █", "   █ ", "  █  ", " █   ", " █   ", " █   "],  # 7
    [" ███ ", "█   █", "█   █", " ███ ", "█   █", "█   █", " ███ "],  # 8
    [" ███ ", "█   █", "█   █", " ████", "    █", "█   █", " ███ "],  # 9
]

_DASH: list[str] = ["     ", "     ", "     ", "█████", "     ", "     ", "     "]

_ROWS = 7


def make_big_display(text: str) -> str:
    """Render ``text`` (digits and dashes) as a 7-row block of glyphs.

    Any character that is not a digit is rendered as a dash, matching the
    original behaviour. Vertical centering is left to the surrounding widget.
    """
    glyphs = [_BIG_DIGITS[int(c)] if c.isdigit() else _DASH for c in text]
    lines = []
    for row in range(_ROWS):
        lines.append(" ".join(glyph[row] for glyph in glyphs))
    return "\n".join(lines)


def parse_time_input(raw: str) -> Optional[int]:
    """Parse ``MM:SS`` or bare ``SS`` into a number of seconds.

    Returns ``None`` when the input is not a valid duration.
    """
    raw = raw.strip()
    if not raw:
        return None
    if ":" in raw:
        minutes_str, _, seconds_str = raw.partition(":")
        try:
            minutes = int(minutes_str)
            seconds = int(seconds_str)
        except ValueError:
            return None
        if 0 <= seconds < 60:
            return minutes * 60 + seconds
        return None
    try:
        return int(raw)
    except ValueError:
        return None


def format_duration(total_seconds: int) -> str:
    """Format a whole number of seconds as ``MM:SS``."""
    minutes, seconds = divmod(int(total_seconds), 60)
    return f"{minutes:02d}:{seconds:02d}"
