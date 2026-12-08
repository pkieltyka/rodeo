<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/lockup-dark.svg">
  <img src="assets/lockup-light.svg" alt="rodeo" height="64">
</picture>

> Round up your terminals.

rodeo is a keyboard-first terminal UI for [herdr-core](https://github.com/herdrdev/herdr-core) (`hc`). It shares spaces, tabs & panes with the Herdr desktop app. Make a split in rodeo and it shows up in the app, and the other way around.

`hc` owns every program. rodeo only owns the UI, so you can close it, open it again, or run two at once. Your terminals keep running the whole time.

## New features in the pkieltyka fork

This fork tracks [lukeed/rodeo](https://github.com/lukeed/rodeo) and adds:

* **`type = "keys"` custom commands:** a `[[keys.command]]` can type keys into the focused pane as if you pressed them, like `command = "ctrl+e ctrl+u ctrl+d"`. Unlike `hc keys`, there's no ~3 s wait after your last keystroke, so a key like `ctrl+w` can close a tab instantly ([#7](https://github.com/pkieltyka/rodeo/pull/7))
* **`HERDR_ACTIVE_TERMINAL_ID`:** shell, pane & popup commands get the focused pane's hc terminal ID, and pane commands now get the `HERDR_ACTIVE_*` variables too ([#7](https://github.com/pkieltyka/rodeo/pull/7))
* **Folder names on tabs:** with `ui.show_folder_on_tabs = true`, unnamed tabs show `<number>:<folder>` (like `2:api`) from the focused pane's directory, like a tmux tab bar ([#2](https://github.com/pkieltyka/rodeo/pull/2))
* **Closing a tab shows its neighbor:** rodeo shows the next tab (or the previous one, if you closed the last) instead of jumping back to the first ([#1](https://github.com/pkieltyka/rodeo/pull/1))
* **Copy-mode mouse selection:** dragging the mouse in copy mode is highlighted, and keyboard & mouse share one selection ([#8](https://github.com/pkieltyka/rodeo/pull/8))
* **Child terminals under their agent:** terminals an agent starts with `hc run` are listed under it in the agents panel, the mobile switcher & the goto picker, and open in a view-only popup (merged from the open upstream PR [lukeed/rodeo#5](https://github.com/lukeed/rodeo/pull/5))
* **"Copy terminal ID"** in a pane's right-click menu (merged from the open upstream PR [lukeed/rodeo#6](https://github.com/lukeed/rodeo/pull/6))
* **An example config:** [`rodeo.toml`](rodeo.toml), with Alt to move around and Ctrl to open & close (see [Example config](#example-config))
* **`make build` / `make run`:** builds without mise, using `nix shell nixpkgs#zig_0_15` when zig 0.15 isn't on your `PATH`

## Features

* Workspaces, tabs & splits, all from the keyboard (`ctrl+b` prefix) or the mouse
* Shares its layout with the Herdr desktop app & other rodeo clients
* Agent states (blocked, working, done, idle) at a glance, with toasts & sounds
* Other machines through `hc`'s machine links
* Worktrees, popups, copy mode, image paste, links & kitty graphics
* Your Herdr TUI keys & config work as is (see below)

## Requirements

* [`hc`](https://github.com/herdrdev/herdr-core) 0.1.18 or newer, on your `PATH`
* Linux or macOS

## Install

This fork's releases are on [GitHub](https://github.com/pkieltyka/rodeo/releases). Download the binary for your machine and put it on your `PATH`:

```sh
$ mkdir -p ~/.local/bin
$ curl -fsSL https://github.com/pkieltyka/rodeo/releases/latest/download/rodeo-x86_64-unknown-linux-musl.tar.gz | tar xz -C ~/.local/bin rodeo
$ rodeo --version
```

Swap the target for your machine: `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`, `aarch64-apple-darwin` or `x86_64-apple-darwin`. Each archive has a `.sha256` beside it, and `packslip.sigstore.json` signs them all. The Linux binaries are static, so they run on any distro.

Or build from source (see [Development](#development)).

> [!NOTE]
> The installers on [rodeo.lukeed.com](https://rodeo.lukeed.com/docs/install/) (`curl -fsSL https://rodeo.lukeed.com | sh`, `brew install lukeed/tap/rodeo`, `packslip:github.com/lukeed/rodeo`) install upstream rodeo, without this fork's features.

## Usage

```sh
$ rodeo                    # open on the default hc session
$ rodeo --session work     # open on another hc session
```

Detach with `prefix+q`. Your terminals keep running in `hc`, and come right back when you open rodeo again.

Press `prefix+?` to see every key bind.

## Config

rodeo reads `~/.config/rodeo/config.toml`.

```sh
$ rodeo --default-config   # print the full default config
$ rodeo config check       # check your config
$ rodeo config reset-keys  # drop [keys] from your config (keeps a backup)
```

### Example config

[`rodeo.toml`](rodeo.toml) is a full config to start from. Copy it to `~/.config/rodeo/config.toml`:

```sh
$ cp rodeo.toml ~/.config/rodeo/config.toml
$ rodeo config check
```

**Alt** moves you around, and **Ctrl** does the common one-shot actions:

| Keys | Does |
|---|---|
| `alt+left` / `alt+right` | previous / next tab |
| `alt+1..9` | jump to a tab |
| `alt+up` / `alt+down` | previous / next workspace |
| `alt+shift+arrows` | move between panes |
| `alt+shift+n` / `alt+shift+m` | split right / split below |
| `alt+f` | zoom the pane (again to unzoom) |
| `ctrl+t` | new tab |
| `ctrl+n` | new workspace |
| `ctrl+w` | close whatever is focused |
| `ctrl+s` | copy mode |
| `alt+v` | paste a clipboard screenshot as a file path |
| `alt+c` | copy the pane's last 1000 lines (Linux, `wl-copy`) |

`ctrl+w` closes gently: it types `ctrl+e ctrl+u ctrl+d` into the pane, so a shell drops any typed text and exits (closing the pane, and the tab with its last pane), and an agent is asked to quit. Nothing is killed, and a running command is never interrupted. The rarer actions stay on the `ctrl+\` prefix, like tmux: press `ctrl+\` then `?` for the full list. The comments in the file explain each setting.

## Coming from Herdr TUI?

rodeo started as Herdr TUI 0.9.5 on `hc`. Same key binds, same screen, same config schema. On the first start, if `~/.config/rodeo/config.toml` doesn't exist and `~/.config/herdr/config.toml` does, rodeo copies it over once. It never touches the Herdr file.

Why? Herdr TUI runs its own server, and the desktop app runs on `hc`. They share no terminals. I wanted my terminal and my app to see the same thing.

It'll drift from Herdr TUI over time. A few parts are already gone:

* **Plugins:** no plugin model
* **Self-update, release notes & onboarding:** rodeo doesn't update itself
* **Agent integrations:** agents report their own state to `hc` (OSC 7501)

Sessions, restore & remote machines belonged to Herdr's own server, so `hc` covers them now. [`docs/parity.md`](docs/parity.md) has the full list, row by row.

## Development

You need Rust and zig 0.15 (`libghostty-vt` is built with zig, and newer zig versions don't work). The `Makefile` finds zig 0.15 on your `PATH`, or else runs the build inside `nix shell nixpkgs#zig_0_15`:

```sh
$ git clone https://github.com/pkieltyka/rodeo.git
$ cd rodeo
$ make build                          # builds bin/rodeo
$ make run ARGS="--session scratch"   # runs it on a scratch hc session
$ cp bin/rodeo ~/.local/bin/          # optional: put it on your PATH
```

Checks (with zig 0.15 on your `PATH`, drop the `nix shell nixpkgs#zig_0_15 -c` prefix):

```sh
$ cargo fmt --all --check
$ nix shell nixpkgs#zig_0_15 -c cargo clippy --workspace --all-targets --locked -- -D warnings
$ env -u NO_COLOR nix shell nixpkgs#zig_0_15 -c cargo test --workspace --locked
```

If you use [`mise`](https://mise.jdx.dev), `mise install` pins Rust and zig, and `mise run check` runs the same checks.

The tests start their own isolated `hc` core, so they never touch your terminals. Some of them also need `tmux`, and `NO_COLOR` must be unset.

Start with [`docs/plan.md`](docs/plan.md) and [`docs/architecture.md`](docs/architecture.md).

## License

MIT © Luke Edwards
