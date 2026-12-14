---
title: "Install"
ordem: "01"
summary: "Requirements, install commands, and how to check the CLI works."
---

All three frameworks are command line tools. Install one, or install all
three. They do not share code, so they never conflict.

## Requirements

| Framework | Needs | Version |
| --- | --- | --- |
| Rust on Rush | Rust toolchain | 1.75 or newer |
| Python on Trails | Python | 3.10 or newer |
| Lua on Moonstone | Lua | 5.4 or newer (5.3 works) |

## Rust on Rush

From the `trails-and-rush` repository:

```bash
cd rust-on-rush
cargo install --path .
rush --version
```

Run it without installing:

```bash
cargo run --manifest-path rust-on-rush/Cargo.toml -- --help
```

## Python on Trails

From the `trails-and-rush` repository:

```bash
cd python-on-trails

# with uv
uv venv
uv pip install -e .

# or with pip
python -m venv .venv
.venv/bin/pip install -e .
```

Activate the environment before using the command:

```bash
source .venv/bin/activate
trails --version
```

## Lua on Moonstone

From the `trails-and-rush` repository:

```bash
cd lua-on-moonstone
lua bin/moonstone --version
```

Or install the command:

```bash
sudo make install
moonstone --version
```

## Check the install

```bash
rush --help
trails --help
moonstone --help
```

All three print the same four commands: `init`, `generate`, `serve`, `build`.
`generate` has the short alias `g`.

## Where the commands live

| Command | Installed by | Typical path |
| --- | --- | --- |
| `rush` | `cargo install` | `~/.cargo/bin/rush` |
| `trails` | `pip install -e .` | `.venv/bin/trails` |
| `moonstone` | `make install` | `/usr/local/bin/moonstone` |

If the shell cannot find the command, the install folder is not on `PATH`.
For Rust, reopen the shell. For Python, activate the virtual environment.
