# Issue #6: Ctrl+W close via a custom command

Base: main at 49b6a7ecec77600aed51d86d655c41f95f52d09c. Issue: pkieltyka/rodeo#6.

## Decision

1. **Env var (as the issue asks).** Every custom command type (`shell`, `pane`, `popup`) gets `HERDR_ACTIVE_TERMINAL_ID`: the focused pane's hc terminal ID on the machine where the command runs.
2. **Instant keys (beyond the issue; the owner approved it in factory message 27, on condition that architect-2 agrees).** A rodeo-only command type, `type = "keys"`, types key names into the focused pane over the attach stream rodeo already holds. This is what makes criterion 4 reachable; part 1 alone does not.
3. **Close path: no change.** rodeo removes the pane and tab about 15 ms after hc reports the exit (measured). Criterion 3 needs no fix.

Parts 1 and 2 are independent. Without part 2, criterion 4 is not met, for the reason below.

## Measurements

Architect's spike: isolated cores (own `HC_SESSION`, `HOME` and XDG dirs under `TMPDIR`), hc 0.1.20, `/bin/sh`, a viewer attached through a pty to stand in for rodeo.

| What | Time |
|---|---|
| `hc keys <t> <key>`, nobody typed in that terminal lately (also right after program output) | 32-36 ms |
| `hc keys <t> <key>` 0.1 s after a person typed a key through the attach | 2932 ms |
| `hc keys <t> <key>` 5 s after the person's last key | 32 ms |
| `hc keys <t> ctrl+d` returning, to hc's `finished` event (`exited`), with and without `--keep` | about 8 ms |
| `doc.get` through `hc connect`, with and without `jq` | 3-5 ms |
| `hc exec -- /bin/sh -c true` / `-lc true` | 4 ms / 6 ms |

`HC_SETTLE_MS=0` (set by `crates/hc/src/testing.rs:40`) does not change the 2932 ms.

lead-dev's runs (factory message 31): `./bin/rodeo` from main 49b6a7e under tmux, isolated hc 0.1.20 cores, bash panes, 3 spaces / 10 tabs / 20 panes. They agree with the table above and add rodeo's side:

| What | Time |
|---|---|
| hc's exit time to the pane leaving the doc (15 runs; includes a ~7 ms polling step) | median 10 ms, worst 20 ms |
| hc's exit time to the tab leaving the screen | median 15 ms, worst 22 ms |
| Key press to tab gone: Ctrl+D typed into the pane through rodeo | about 20 ms |
| Key press to tab gone: the owner's Ctrl+W binding, pane without a key for 5 s | about 20 ms |
| Key press to tab gone: the owner's Ctrl+W binding 0.5 s after typing in the pane | about 2515 ms, all of it before the shell exits |
| The owner's whole command through `machine.exec`, quiet pane | 52 ms |

## Why part 1 alone does not meet criterion 4

hc holds `hc keys` until about 3 s after the last key a person typed into that terminal. `hc schema`, method `terminal.keys`: "Press named keys, encoded for the program's current keyboard modes, after ~3 s of quiet." It has no parameter to skip the wait; `terminal.send` waits too; `terminal.attach` input is the only write path without it. The owner's case is the slow one by nature: type in the pane, then press Ctrl+W. A one-call `hc keys "$HERDR_ACTIVE_TERMINAL_ID" ctrl+d` saves the 3-5 ms lookup and keeps the ~2.9 s.

The doc lookup is not the cause, and hc reports the exit about 8 ms after the key.

rodeo's own path has no timer, and measures at about 15 ms. Stream CLOSE with `exited` calls `remove_terminal` (`crates/rodeo/src/app/attach.rs:280-291`); `Slot::push` applies the edit to the local doc at once (`crates/rodeo/src/sync.rs`), and `after_docs` relays out and marks the frame dirty (`crates/rodeo/src/app/docs.rs`). `check_gone` and its 5 s `GRACE` (`app/reconcile.rs`) only run when no CLOSE came.

## Part 1: `HERDR_ACTIVE_TERMINAL_ID`

**Name.** `HERDR_ACTIVE_TERMINAL_ID`. It joins the family users already read about (`HERDR_ACTIVE_WORKSPACE_ID`, `_TAB_ID`, `_PANE_ID`, `_PANE_CWD`) and follows its rule: ids are local to the machine the command runs on.

**Value.** The focused pane's terminal address without the machine prefix: `t7` for a local pane and for `vps/t7`. It is the value `HC_TERMINAL_ID` has inside that pane, and what the pane menu's "Copy terminal ID" copies (`overlays.rs:146-150`).

**Remote machines.** A space lives in one machine's doc, so the focused pane's machine is `active_machine()`. All three types already run there: `shell` with `machine.exec` and `on`, `pane` and `popup` with `terminal.run` and `on`. So `t7` is that machine's own id and `hc keys "$HERDR_ACTIVE_TERMINAL_ID" ctrl+d` needs no machine prefix.

**No terminal.** The variable is left out (not set to an empty string) when there is no focused pane, or when the pane still waits for its terminal (address `pending:<pane>`, `ids::is_pending`). This matches the other `HERDR_ACTIVE_*` variables. rodeo does not check that the terminal is live; hc answers `finished` or `not_found` and the `shell` type shows "Command failed".

**In `pane` and `popup` commands** `HC_TERMINAL_ID` is the command's own new terminal, and `HERDR_ACTIVE_TERMINAL_ID` is the pane that had focus when the key was pressed.

**Parity fix that comes with it.** `pane` commands get no `HERDR_ACTIVE_*` variables today: `run_command` calls `split_now`, and `Spawn`/`launch` pass no env (`actions.rs:779-783`, `app/spawn.rs:101-116`). Herdr gives them to every type (`docs/research/herdr-keys-config.md:158`). This plan passes the full `active_env()` to `pane` commands.

### Interfaces

`crates/rodeo/src/ids.rs`, new:

```rust
/// The id that hc on the pane's own machine takes. None while the pane waits for its terminal.
pub fn terminal_id<'a>(address: &'a str, machine: Option<&str>) -> Option<&'a str> {
    (!is_pending(address)).then(|| local(address, machine))
}
```

`crates/rodeo/src/popup.rs`, `App::active_env` (signature unchanged): after `HERDR_ACTIVE_PANE_ID`, take the focused pane's address (`self.machines.pane(&pane).and_then(|p| p.address())`) and insert `HERDR_ACTIVE_TERMINAL_ID` when `terminal_id(&address, machine.as_deref())` is `Some`. `open_popup`, `run_shell_command` and `edit_scrollback` pick it up with no change.

`crates/rodeo/src/app/spawn.rs`:

- `Spawn` gains `pub env: BTreeMap<String, String>`. `launch` sets `RunParams.env` from it. The constructors at lines 203, 234 and 283 pass `BTreeMap::new()`.
- `split_now(&mut self, axis: Axis, argv: Option<Vec<String>>, env: BTreeMap<String, String>, zoom: bool)`. Callers `actions.rs:61`, `actions.rs:62` and `overlays.rs:135` pass `BTreeMap::new()`.

`crates/rodeo/src/actions.rs`, `run_command`, `CommandKind::Pane` arm: call `self.active_env()` first, then `split_now` with its env. Order matters: `open_pane` moves focus to the new pane. The pane's cwd stays as `new_cwd` picks it today.

## Part 2: `type = "keys"`

```toml
[[keys.command]]
key = "ctrl+w"
type = "keys"
command = "ctrl+d"
```

`command` is one or more key names separated by spaces, in the syntax `key` already uses (`KeyCombo::parse`). rodeo sends each through `App::send_key` (`input/keys.rs:89`), the path of a typed key: `pane.term.key` encodes it for the program's keyboard mode and `pane.input` writes it to the attach stream. No hc call, no process, no pause; the same on a remote machine. hc still owns the program, and rodeo adds no state. The keys go straight to the pane, never back through the keymap, so a command cannot trigger itself. With no attached focused pane it does nothing, like typing.

### Interfaces

- `crates/config/src/keys.rs`: `CommandKind::Keys`, serde name `keys`, `as_str` returns `"keys"`.
- `crates/config/src/keymap/mod.rs`: `CustomCommand` gains `pub keys: Vec<KeyCombo>`, empty for the other types.
- `crates/config/src/keymap/build.rs`, `commands()`: for `Keys`, parse each whitespace-separated word with `KeyCombo::parse`. On a word that does not parse, note `invalid key in custom command: keys.command[{index}].command = "{word}"; disabling custom command` and skip the command. `width`/`height` get the existing "popup size on non-popup" note.
- `crates/rodeo/src/actions.rs`, `run_command`: `CommandKind::Keys => for combo in &command.keys { self.send_key(&KeyEvent::new(combo.code, combo.modifiers)) }`.

## Rejected alternatives

- **`HC_ACTIVE_TERMINAL_ID` or another `HC_*` name.** `HC_*` is hc's namespace, and hc sets `HC_TERMINAL_ID` in the popup or pane that runs the command. A near-identical name beside it invites the wrong one, and a later hc could claim it.
- **`RODEO_ACTIVE_TERMINAL_ID`.** Splits one family of variables over two prefixes for no gain.
- **A machine-qualified value (`vps/t7`).** Not valid for `hc` on `vps`, where the command runs.
- **An empty string when there is no terminal.** `hc keys "" ctrl+d` is a worse error than an unset variable, and `${VAR:?}` cannot tell empty from set.
- **rodeo calls `terminal.keys` itself.** Same ~3 s wait.
- **A flag on `hc keys` that skips the wait.** Right place for scripts, but it is an upstream herdr-core change this team cannot ship, and a process per key press stays slower than the attach stream.
- **Bind `close_pane` to Ctrl+W.** It kills the terminal whatever is on the line; the owner wants Ctrl+D's rule (close only at an empty prompt).
- **Turn the wait off in hc's config.** No setting for it was found: `draft_wait = 0` "keeps only the quiet pause" (`hc --skill`). It would also change delivery for every agent on the machine.
- **Changing rodeo's removal path.** Nothing to remove: it has no wait.

## Steps

Each step ends with `mise run check` green.

1. `ids::terminal_id` with a unit test in `ids.rs`: `t3` -> `t3`; `mac/t3` with machine `mac` -> `t3`; `pending:p3` and `mac/pending:p3` -> `None`.
2. `active_env` inserts the variable. Test in `crates/rodeo/tests/popups.rs`: a `popup` command and a `shell` command each write `$HERDR_ACTIVE_TERMINAL_ID` and `$HC_TERMINAL_ID` to a file under `$HOME` (the core's root); assert the first equals `h.focused_address()` taken before the key, and for the popup that the second differs.
3. `Spawn.env` and the `split_now` parameter. Test: a `pane` command writes the same two variables plus `$HERDR_ACTIVE_PANE_ID`; assert the terminal id is the pane that had focus before the split, not the new pane.
4. One-call binding, end to end, in `popups.rs`: two tabs, a `shell` command `<hc> keys "$HERDR_ACTIVE_TERMINAL_ID" ctrl+d`, press it, wait until the doc has one address fewer and the other tab shows. Write `<hc>` as the absolute path from `h.core.bin()`: under the test core's cleared env, `/bin/sh -lc` can reset `PATH` and lose `hc` (seen on NixOS). Do not type into the pane first, or this test waits ~3 s.
5. Remote, in `crates/rodeo/tests/machines.rs` with `add_box`: focus a space on `box`, run a `shell` command that writes `$HERDR_ACTIVE_TERMINAL_ID` and the exit code of `<hc> get "$HERDR_ACTIVE_TERMINAL_ID"` (absolute path again); assert the id has no `/`, equals `ids::split(focused_address).1`, and the exit code is 0.
6. Part 2. `crates/config/tests/keymap.rs`: `type = "keys"` with `command = "ctrl+d enter"` builds two combos; `command = "ctrl+nope"` gives the diagnostic and no command. `popups.rs`: two tabs, `key = "ctrl+w"`, `type = "keys"`, `command = "ctrl+d"`; type `x` and Backspace in the pane, then press Ctrl+W at once: the tab closes, and the time from that key to the pane leaving the doc is under 1500 ms. The typed keys arm hc's ~2.9 s wait, so this bound fails if the keys ever go through `terminal.keys`. (No test for "text on the line, nothing closes": that is the shell's rule, and `/bin/sh` without line editing does not follow it.)
7. Docs (below).
8. Real terminal, by frontend-dev, on an isolated core: time key press to tab gone for both bindings, once right after typing in the pane and once after 5 s without a key. Record the numbers on the issue (criteria 1 and 4).

## Docs

- `docs/parity.md`: line 97 (`shell`) names `HERDR_ACTIVE_TERMINAL_ID` as a deliberate addition; lines 98-99 (`pane`, `popup`) say they get the `HERDR_ACTIVE_*` env too. With part 2, a new row: `[[keys.command]]` type `keys`, deliberate difference, rodeo only.
- `www/content/docs/keys.md`, "Custom commands": every type gets the variables (today it says only `shell`); list them, with `HERDR_ACTIVE_TERMINAL_ID` as the id for `hc` on that machine, unset while a pane has no terminal; with part 2, the `keys` row in the type table, the Ctrl+W example, and one sentence that `hc keys` waits until you have not typed in that pane for ~3 s, while `type = "keys"` does not wait.
- `www/content/docs/herdr.md:66`: add the new variable (and the `keys` type) under "What works another way".
- `docs/architecture.md`, "Input": one line for `keys` commands, with part 2.

## Risks and what to probe

- **Risky assumption (developer and reviewers):** `hc` started by `machine.exec` or `terminal.run` on a machine reaches the core that owns that machine's terminals, so the unqualified id resolves. Measured for the local machine in a non-default session: both get the core's `HC_SESSION`, and `hc get t1` resolves. Not measured for a machine added with `--session`; step 5 probes it (`box` is session `m2`). `HC_SOCKET` is not passed on, so a core reached only through an `HC_SOCKET` override is not covered. If step 5 fails, do not qualify the id; report it, and the docs state the limit.
- **Second assumption to probe:** a `keys` command reaches the pane exactly like a typed key, so hc counts it as the person typing. A `hc send` or `hc keys` from an agent to that pane within ~3 s after it will wait, as it does after real typing. That is the intended reading; reviewers should confirm nothing else keys off it.
- **Herdr TUI and `type = "keys"`:** rodeo copies `~/.config/herdr/config.toml` only once, so the two files are separate, but a config with this type will not load in Herdr TUI. Stated in parity.md.
- **Key names:** `type = "keys"` uses rodeo's key syntax, which is close to but not checked against `hc keys` names. The docs say "the same names as `key`". Tests cover `ctrl+d` and `enter`; a combo with shift goes to `pane.term.key` as the parsed `KeyCombo`, which may differ from the event a real shifted key makes, so the developer checks one shifted key by hand.
- **Timing bound in step 6:** 1500 ms against a 2932 ms wait leaves room for a slow CI runner; if it flakes, raise the bound, do not drop the typed keys before it.

## Questions

- architect-2: does `type = "keys"` hold up against a flag on `hc keys` upstream, and is the name right?
