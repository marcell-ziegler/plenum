"""Queue entries and their JSON persistence.

The on-disk format is kept compatible with the original Rust implementation,
which serialised entries with serde's externally-tagged enum representation:
``{"Number": 5}`` for numbers and ``{"Text": "Alice"}`` for free text.
"""

from __future__ import annotations

import json
import os
from dataclasses import dataclass
from pathlib import Path
from typing import Union

__all__ = ["Number", "Text", "Entry", "state_file", "load_queue", "save_queue"]


@dataclass
class Number:
    """A numeric entry in the queue (the default)."""

    value: int


@dataclass
class Text:
    """A free-text (named) entry in the queue."""

    value: str


Entry = Union[Number, Text]


def _entry_to_json(entry: Entry) -> dict:
    if isinstance(entry, Number):
        return {"Number": entry.value}
    return {"Text": entry.value}


def _entry_from_json(data: dict) -> Entry:
    if "Number" in data:
        return Number(int(data["Number"]))
    return Text(str(data["Text"]))


def state_file() -> Path:
    """Locate the state file via ``$XDG_STATE_HOME`` (or ``$HOME/.local/state``).

    Falls back to the system temp directory when neither is set, mirroring the
    original application. The parent directory is created if missing.
    """
    if xdg := os.environ.get("XDG_STATE_HOME"):
        base = Path(xdg)
    elif home := os.environ.get("HOME"):
        base = Path(home) / ".local" / "state"
    else:
        import tempfile

        base = Path(tempfile.gettempdir())

    app_dir = base / "plenum"
    app_dir.mkdir(parents=True, exist_ok=True)
    return app_dir / "queue.json"


def load_queue(path: Path) -> list[Entry]:
    """Load the persisted queue, returning an empty list if none exists."""
    if not path.exists():
        return []
    data = json.loads(path.read_text(encoding="utf-8"))
    return [_entry_from_json(item) for item in data]


def save_queue(path: Path, queue: list[Entry]) -> None:
    """Persist the queue to ``path`` as JSON."""
    payload = [_entry_to_json(entry) for entry in queue]
    path.write_text(json.dumps(payload), encoding="utf-8")
