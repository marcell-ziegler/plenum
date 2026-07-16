"""Timer parsing/formatting helpers."""

from __future__ import annotations

from typing import Optional

__all__ = ["parse_time_input", "format_duration"]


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
