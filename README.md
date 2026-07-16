# plenum

A small terminal UI (TUI) **speaker-queue for meetings** — _Talarlista för AUs plenum_.

It keeps a FIFO queue of speakers (either numbered placards or free-text names),
highlights the current speaker in a large display, and offers an optional
per-speaker countdown timer that blinks when time runs out. The queue is
persisted between runs, so it survives restarts.

This is a Python + [Textual] port of the original Rust/[Ratatui] application.
The on-disk queue format is unchanged, so existing state files keep working.

## Install

With [`uv`]:

```sh
uv tool install .        # from a checkout
uv run plenum            # run without installing
```

Or with `pip`:

```sh
pip install .
plenum
```

Arch Linux users can build the package with the bundled `PKGBUILD`
(`makepkg -si`).

## Usage

Run `plenum` and use the keyboard:

| Key            | Action                                             |
| -------------- | -------------------------------------------------- |
| digits + Enter | Add a numbered speaker to the queue                |
| `Space`        | Advance to the next speaker (pops the current one) |
| `t`            | Text mode: add a free-text name + Enter            |
| `s`            | Set timer: type `MM:SS` (or `none`/`off`) + Enter  |
| `c`            | Clear the whole queue                              |
| `Backspace`    | Edit the current input                             |
| `q` / `Esc` / `Ctrl-C` | Quit                                       |

The queue is stored at `$XDG_STATE_HOME/plenum/queue.json`
(falling back to `~/.local/state/plenum/queue.json`).

## Development

```sh
uv sync            # create the environment
uv run plenum      # run the app
uv run pytest      # run the tests
```

## License

Copyright (c) Marcell Ziegler <marcell.ziegler.22@gmail.com>

This project is licensed under the MIT license ([LICENSE] or <http://opensource.org/licenses/MIT>)

[Ratatui]: https://ratatui.rs
[Textual]: https://textual.textualize.io
[`uv`]: https://docs.astral.sh/uv/
[LICENSE]: ./LICENSE
