import json

import pytest

from plenum.app import PlenumApp
from plenum.display import format_duration, parse_time_input
from plenum.storage import Number, Text, load_queue, save_queue


@pytest.fixture(autouse=True)
def isolated_state(tmp_path, monkeypatch):
    """Keep every test off the real state file."""
    monkeypatch.setenv("XDG_STATE_HOME", str(tmp_path))


# -- pure helpers ------------------------------------------------------------


def test_parse_time_input():
    assert parse_time_input("05:00") == 300
    assert parse_time_input("2:05") == 125
    assert parse_time_input("90") == 90
    assert parse_time_input("1:60") is None  # seconds must be < 60
    assert parse_time_input("") is None
    assert parse_time_input("abc") is None


def test_format_duration():
    assert format_duration(0) == "00:00"
    assert format_duration(9) == "00:09"
    assert format_duration(300) == "05:00"


# -- persistence -------------------------------------------------------------


def test_storage_is_rust_compatible(tmp_path):
    path = tmp_path / "queue.json"
    save_queue(path, [Number(5), Text("Alice")])
    assert json.loads(path.read_text()) == [{"Number": 5}, {"Text": "Alice"}]
    assert load_queue(path) == [Number(5), Text("Alice")]


def test_load_missing_returns_empty(tmp_path):
    assert load_queue(tmp_path / "nope.json") == []


# -- app behaviour (driven through the real TUI) -----------------------------


async def test_add_advance_clear():
    app = PlenumApp()
    async with app.run_test() as pilot:
        await pilot.press("1", "2", "enter")
        await pilot.press("7", "enter")
        assert [e.value for e in app.queue] == [12, 7]

        await pilot.press("space")  # advance past 12
        assert [e.value for e in app.queue] == [7]

        await pilot.press("c")  # clear all
        assert list(app.queue) == []


async def test_current_display_switches_between_digits_and_label():
    from textual.widgets import Digits, Static

    app = PlenumApp()
    async with app.run_test() as pilot:
        digits = app.query_one("#current-digits", Digits)
        label = app.query_one("#current-text", Static)

        # empty queue -> Digits shows a dash
        assert digits.display and not label.display
        assert digits.value == "-"

        # a number -> Digits
        await pilot.press("4", "2", "enter")
        assert digits.display and not label.display
        assert digits.value == "42"

        # advance to a named speaker -> label
        await pilot.press("t")
        await pilot.press("A", "n", "n", "a", "enter")
        await pilot.press("space")  # pop 42, "Anna" becomes current
        assert label.display and not digits.display
        assert "Anna" in str(label.render())


async def test_text_mode_accepts_spaces():
    app = PlenumApp()
    async with app.run_test() as pilot:
        await pilot.press("t")
        assert app.text_mode
        await pilot.press("A", "l", "i", "space", "B", "enter")
        assert not app.text_mode
        assert app.queue[-1] == Text("Ali B")


async def test_empty_name_not_added():
    app = PlenumApp()
    async with app.run_test() as pilot:
        await pilot.press("t")
        await pilot.press("enter")
        assert list(app.queue) == []
        assert app.message == "Empty name, not added"


async def test_timer_set_and_disable():
    app = PlenumApp()
    async with app.run_test() as pilot:
        await pilot.press("5", "enter")  # a current speaker => timer starts
        await pilot.press("s")
        await pilot.press("0", "3", ":", "0", "0", "enter")
        assert app.timer_config == 180
        assert app.timer_start is not None

        await pilot.press("s")  # prefilled with "03:00"
        for _ in range("03:00".__len__()):
            await pilot.press("backspace")
        await pilot.press("n", "o", "n", "e", "enter")
        assert app.timer_config is None
        assert app.timer_start is None


async def test_queue_persists_across_instances():
    app = PlenumApp()
    async with app.run_test() as pilot:
        await pilot.press("9", "enter")

    reloaded = PlenumApp()
    assert [e.value for e in reloaded.queue] == [9]
