mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use common::{Harness, run, toml_string};
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::style::Modifier;
use rodeo::view::Mode;

fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    std::fs::create_dir_all(dir).expect("a bin dir");
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("a script");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    path
}

fn with_bin(h: &mut Harness, bin: &Path) {
    let path = format!(
        "{}:{}",
        bin.display(),
        h.app()
            .env
            .get("PATH")
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
    );
    h.app_mut().env.set("PATH", path);
}

fn fake_clipboard(h: &mut Harness, image: bool) {
    let bin = h.core.root().join("bin");
    let png = r"printf '\211PNG\r\n\032\nfake'";
    let empty = "echo 'no image' >&2; exit 1";
    if cfg!(target_os = "macos") {
        let body = if image {
            format!(
                r#"out=$(printf '%s\n' "$2" | sed -n 's/.*POSIX file "\(.*\)" with.*/\1/p'); {png} > "$out""#
            )
        } else {
            empty.to_owned()
        };
        script(&bin, "osascript", &body);
    } else {
        script(&bin, "wl-paste", if image { png } else { empty });
        h.app_mut().env.set("WAYLAND_DISPLAY", "wayland-test");
        h.app_mut().env.remove("DISPLAY");
    }
    with_bin(h, &bin);
}

async fn until_file(
    h: &mut Harness,
    path: &Path,
    what: &str,
    done: impl Fn(&str) -> bool,
) -> String {
    h.until(what, |_| {
        std::fs::read_to_string(path).is_ok_and(|text| done(&text))
    })
    .await;
    std::fs::read_to_string(path).unwrap_or_default()
}

fn find(screen: &str, text: &str) -> Option<(u16, u16)> {
    screen.lines().enumerate().find_map(|(y, line)| {
        let at = line.find(text)?;
        let x = line[..at].chars().count();
        Some((u16::try_from(x).ok()?, u16::try_from(y).ok()?))
    })
}

#[test]
fn popup_commands_take_every_key_until_they_exit() {
    run(|| async {
        let config = r#"
[[keys.command]]
key = "prefix+y"
type = "popup"
width = 40
height = 10
command = "printf 'in-popup\n'; read x; echo \"got-$x\" > popup.txt"
"#;
        let mut h = Harness::with_config(config).await;
        h.ready().await;
        h.prefix_char('y').await;
        h.until("the popup", |h| {
            let screen = h.screen();
            screen.contains("in-popup") && screen.contains("┌popup")
        })
        .await;
        let address = h.app().paste_target().expect("the popup terminal");
        assert_ne!(Some(address.clone()), h.focused_address());
        let record = h.outside.get(&address).await.expect("the popup record");
        assert_eq!(record.label(rodeo::popup::LABEL), Some("1"));
        assert!(record.label("herdr.space").is_none());
        assert_eq!((record.cols, record.rows), (37, 8));
        h.press(KeyCode::Char('b'), KeyModifiers::CONTROL).await;
        assert_eq!(h.app().view.mode, Mode::Terminal);
        h.press(KeyCode::Esc, KeyModifiers::NONE).await;
        h.typed("abc\r").await;
        let out = h.core.root().join("popup.txt");
        let text = until_file(&mut h, &out, "the popup output", |t| t.contains("abc")).await;
        assert!(text.starts_with("got-"), "{text:?}");
        h.until("the popup to close", |h| h.app().popup.is_none())
            .await;
        assert!(!h.screen().contains("┌popup"));
        assert_eq!(h.doc().addresses().len(), 1);
        h.typed("echo back-$((1+1))\r").await;
        h.until("keys back in the pane", |h| h.screen().contains("back-2"))
            .await;
    });
}

#[test]
fn edit_scrollback_opens_the_editor_in_a_popup() {
    run(|| async {
        let mut h = Harness::start().await;
        h.ready().await;
        h.typed("echo marker-$((6*7))\r").await;
        h.until("the marker", |h| h.screen().contains("marker-42"))
            .await;
        let root = h.core.root().to_path_buf();
        let seen = root.join("seen.txt");
        let editor = script(
            &root.join("bin"),
            "ed",
            &format!(
                "cat \"$1\" > {seen}; echo \"$1\" > {seen}.path",
                seen = seen.display()
            ),
        );
        h.app_mut().env.set("EDITOR", editor.display().to_string());
        h.prefix_char('e').await;
        let text = until_file(&mut h, &seen, "the editor input", |t| {
            t.contains("marker-42")
        })
        .await;
        assert!(text.contains("echo marker-$((6*7))"), "{text}");
        h.until("the popup to close", |h| h.app().popup.is_none())
            .await;
        let path = std::fs::read_to_string(root.join("seen.txt.path")).expect("the temp path");
        assert!(!Path::new(path.trim()).exists(), "the temp file is removed");
    });
}

#[test]
fn ctrl_v_pastes_a_clipboard_image_path() {
    run(|| async {
        let mut h = Harness::start().await;
        h.ready().await;
        let root = h.core.root().to_path_buf();
        fake_clipboard(&mut h, true);
        h.typed("read -r p; printf '%s' \"$p\" > got.txt\r").await;
        h.settle().await;
        h.press(KeyCode::Char('v'), KeyModifiers::CONTROL).await;
        let got = root.join("got.txt");
        h.until("the pasted path", |h| h.screen().contains("clipboard.png"))
            .await;
        h.typed("\r").await;
        let text = until_file(&mut h, &got, "the read path", |t| {
            t.contains("clipboard.png")
        })
        .await;
        assert!(text.starts_with('\'') && text.ends_with('\''), "{text:?}");
        let path = text.trim_matches('\'');
        let bytes = std::fs::read(path).expect("the put file");
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    });
}

#[test]
fn ctrl_v_without_an_image_reaches_the_pane() {
    run(|| async {
        let mut h = Harness::start().await;
        h.ready().await;
        let root = h.core.root().to_path_buf();
        fake_clipboard(&mut h, false);
        h.typed(
            "stty raw -echo; echo raw-$((4+5)); head -c1 | od -An -tx1 > key.txt; stty sane; echo sane-$((4+6))\r",
        )
        .await;
        h.until("raw mode", |h| h.screen().contains("raw-9")).await;
        h.press(KeyCode::Char('v'), KeyModifiers::CONTROL).await;
        let text = until_file(&mut h, &root.join("key.txt"), "the key byte", |t| {
            !t.trim().is_empty()
        })
        .await;
        assert_eq!(text.trim(), "16");
        h.until("canonical mode again", |h| h.screen().contains("sane-10"))
            .await;
    });
}

#[test]
fn ctrl_hover_underlines_links_and_ctrl_click_opens_them() {
    run(|| async {
        let mut h = Harness::start().await;
        h.ready().await;
        let root = h.core.root().to_path_buf();
        let bin = root.join("bin");
        let opened = root.join("opened.txt");
        script(
            &bin,
            "xdg-open",
            &format!("echo \"$1\" > {}", opened.display()),
        );
        script(&bin, "open", &format!("echo \"$1\" > {}", opened.display()));
        with_bin(&mut h, &bin);
        h.typed("printf '\\033]8;;https://example.com/x\\033\\\\%s\\033]8;;\\033\\\\\\n' CLICK$((1))ME\r")
            .await;
        h.until("the link text", |h| h.screen().contains("CLICK1ME"))
            .await;
        let (x, y) = find(&h.screen(), "CLICK1ME").expect("the link on screen");
        let mouse = |kind, modifiers| {
            Event::Mouse(MouseEvent {
                kind,
                column: x + 2,
                row: y,
                modifiers,
            })
        };
        h.send(mouse(MouseEventKind::Moved, KeyModifiers::CONTROL));
        h.pump().await;
        h.screen();
        let underlined = |h: &Harness, col: u16| {
            h.runner.terminal.backend().buffer()[(col, y)]
                .modifier
                .contains(Modifier::UNDERLINED)
        };
        assert!(underlined(&h, x) && underlined(&h, x + 7));
        assert!(!underlined(&h, x + 8));
        h.send(mouse(MouseEventKind::Moved, KeyModifiers::NONE));
        h.pump().await;
        h.screen();
        assert!(!underlined(&h, x));
        h.send(mouse(
            MouseEventKind::Down(MouseButton::Left),
            KeyModifiers::CONTROL,
        ));
        h.send(mouse(
            MouseEventKind::Up(MouseButton::Left),
            KeyModifiers::CONTROL,
        ));
        h.pump().await;
        let text = until_file(&mut h, &opened, "the opened link", |t| !t.is_empty()).await;
        assert_eq!(text.trim(), "https://example.com/x");
        assert!(h.app().view.selection.is_none());
        h.send(Event::Key(KeyEvent::new(
            KeyCode::Char('x'),
            KeyModifiers::NONE,
        )));
        h.pump().await;
    });
}

const LONG_POPUP: &str = r#"
[[keys.command]]
key = "prefix+y"
type = "popup"
command = "printf 'long-popup\n'; sleep 600"
"#;

async fn ended(h: &Harness, address: &str) -> bool {
    h.outside
        .get(address)
        .await
        .map_or(true, |t| t.is_finished())
}

#[test]
fn quitting_ends_an_open_popup() {
    run(|| async {
        let mut h = Harness::with_config(LONG_POPUP).await;
        h.ready().await;
        h.prefix_char('y').await;
        h.until("the popup", |h| h.screen().contains("long-popup"))
            .await;
        let address = h.app().paste_target().expect("the popup terminal");
        let record = h.outside.get(&address).await.expect("the popup record");
        let owner = format!("testhost:{}", std::process::id());
        assert_eq!(record.label(rodeo::popup::OWNER), Some(owner.as_str()));
        let _ = h.runner.sender().send(rodeo::app::Msg::Quit);
        tokio::time::timeout(common::WITHIN, h.runner.run())
            .await
            .expect("rodeo quits");
        assert!(ended(&h, &address).await, "the popup outlived rodeo");
    });
}

async fn stray(h: &Harness, owner: &str) -> String {
    let params = hc::RunParams {
        argv: vec!["sleep".into(), "600".into()],
        labels: [
            (rodeo::popup::LABEL.to_owned(), "1".to_owned()),
            (rodeo::popup::OWNER.to_owned(), owner.to_owned()),
        ]
        .into(),
        rm: true,
        ..hc::RunParams::default()
    };
    h.outside.run(&params).await.expect("a stray popup").address
}

#[test]
fn a_new_client_ends_popups_whose_owner_is_gone() {
    run(|| async {
        let mut h = Harness::start().await;
        h.ready().await;
        let mut child = std::process::Command::new("true").spawn().expect("true");
        let gone = child.id();
        child.wait().expect("true exits");
        let dead = stray(&h, &format!("testhost:{gone}")).await;
        let live = stray(&h, &format!("testhost:{}", std::process::id())).await;
        let elsewhere = stray(&h, &format!("otherhost:{gone}")).await;
        let mut other = h.second();
        let started = std::time::Instant::now();
        while !ended(&h, &dead).await {
            assert!(
                started.elapsed() < common::WITHIN,
                "the orphan popup still runs"
            );
            h.both(&mut other).await;
        }
        for _ in 0..10 {
            h.both(&mut other).await;
        }
        assert!(!ended(&h, &live).await, "a live owner keeps its popup");
        assert!(!ended(&h, &elsewhere).await, "another host keeps its popup");
    });
}

fn bind(h: &mut Harness, text: &str) {
    std::fs::write(&h.config_path, text).expect("a config");
    h.app_mut().reload_config();
    assert!(!h.app().keymap.commands().is_empty(), "{text}");
}

fn ctrl_w_runs(h: &mut Harness, kind: &str, command: &str) {
    bind(
        h,
        &format!(
            "[[keys.command]]\nkey = \"ctrl+w\"\ntype = \"{kind}\"\ncommand = {}\n",
            toml_string(command)
        ),
    );
}

async fn ctrl_w(h: &mut Harness) {
    h.press(KeyCode::Char('w'), KeyModifiers::CONTROL).await;
}

async fn second_tab(h: &mut Harness) -> String {
    let first = h.focused_address().expect("a first pane");
    h.prefix_char('c').await;
    h.press(KeyCode::Enter, KeyModifiers::NONE).await;
    h.until("a second tab with a prompt", |h| {
        let address = h.focused_address().unwrap_or_default();
        h.doc().addresses().len() == 2
            && address != first
            && !rodeo::ids::is_pending(&address)
            && h.app()
                .panes
                .get(&address)
                .is_some_and(|p| p.link == rodeo::panes::Link::Attached)
            && h.pane_text(&address).contains('$')
    })
    .await;
    h.focused_address().expect("the second pane")
}

const ENV_LINE: &str =
    r#"printf '%s|%s|%s\n' "$HERDR_ACTIVE_TERMINAL_ID" "$HC_TERMINAL_ID" "$HERDR_ACTIVE_PANE_ID""#;

fn fields(text: &str) -> Vec<String> {
    text.trim().split('|').map(str::to_owned).collect()
}

#[test]
fn custom_commands_get_the_focused_terminal_id() {
    run(|| async {
        let mut h = Harness::start().await;
        h.ready().await;
        let root = h.core.root().to_path_buf();
        let focused = h.focused_address().expect("a focused pane");
        let pane = h.focused().expect("a focused pane key");

        ctrl_w_runs(
            &mut h,
            "shell",
            &format!("{ENV_LINE} > \"$HOME/shell.txt\""),
        );
        ctrl_w(&mut h).await;
        let shell = until_file(&mut h, &root.join("shell.txt"), "the shell command", |t| {
            t.ends_with('\n')
        })
        .await;
        let shell = fields(&shell);
        assert_eq!(shell[0], focused, "{shell:?}");
        assert_eq!(shell[2], pane, "{shell:?}");

        ctrl_w_runs(
            &mut h,
            "popup",
            &format!("{ENV_LINE} > \"$HOME/popup.txt\""),
        );
        ctrl_w(&mut h).await;
        let popup = until_file(&mut h, &root.join("popup.txt"), "the popup command", |t| {
            t.ends_with('\n')
        })
        .await;
        let popup = fields(&popup);
        assert_eq!(popup[0], focused, "{popup:?}");
        assert!(!popup[1].is_empty(), "{popup:?}");
        assert_ne!(popup[1], focused, "{popup:?}");
        h.until("the popup to close", |h| h.app().popup.is_none())
            .await;
    });
}

#[test]
fn a_pane_command_gets_the_pane_that_had_focus() {
    run(|| async {
        let mut h = Harness::start().await;
        h.ready().await;
        let root = h.core.root().to_path_buf();
        let focused = h.focused_address().expect("a focused pane");
        let pane = h.focused().expect("a focused pane key");
        ctrl_w_runs(&mut h, "pane", &format!("{ENV_LINE} > \"$HOME/pane.txt\""));
        ctrl_w(&mut h).await;
        let text = until_file(&mut h, &root.join("pane.txt"), "the pane command", |t| {
            t.ends_with('\n')
        })
        .await;
        let got = fields(&text);
        assert_eq!(got[0], focused, "{got:?}");
        assert!(!got[1].is_empty(), "{got:?}");
        assert_ne!(got[1], focused, "the command's own terminal: {got:?}");
        assert_eq!(got[2], pane, "{got:?}");
        h.until("the temporary pane to close", |h| {
            h.doc().addresses().len() == 1
        })
        .await;
    });
}

#[test]
fn a_pending_pane_has_no_terminal_id() {
    run(|| async {
        let mut h = Harness::start().await;
        h.ready().await;
        h.app_mut().split_now(
            doc::Axis::Row,
            None,
            std::collections::BTreeMap::new(),
            false,
        );
        let address = h.focused_address().expect("the new pane");
        assert!(rodeo::ids::is_pending(&address), "{address}");
        let (env, _) = h.app().active_env();
        assert!(env.contains_key("HERDR_ACTIVE_PANE_ID"), "{env:?}");
        assert!(!env.contains_key("HERDR_ACTIVE_TERMINAL_ID"), "{env:?}");
        h.until("the split's terminal", |h| {
            h.focused_address()
                .is_some_and(|a| !rodeo::ids::is_pending(&a))
        })
        .await;
        let (env, _) = h.app().active_env();
        assert_eq!(
            env.get("HERDR_ACTIVE_TERMINAL_ID"),
            h.focused_address().as_ref()
        );
    });
}

#[test]
fn one_hc_keys_call_closes_the_focused_tab() {
    run(|| async {
        let mut h = Harness::start().await;
        h.ready().await;
        let first = h.focused_address().expect("a first pane");
        let hc = rodeo::clipboard::shell_quote(&h.core.bin().display().to_string());
        ctrl_w_runs(
            &mut h,
            "shell",
            &format!("{hc} keys \"$HERDR_ACTIVE_TERMINAL_ID\" ctrl+d"),
        );
        let second = second_tab(&mut h).await;
        ctrl_w(&mut h).await;
        h.until("the second tab to close", |h| {
            h.doc().addresses() == vec![first.clone()]
                && h.focused_address().as_deref() == Some(first.as_str())
        })
        .await;
        assert!(!h.doc().addresses().contains(&second));
    });
}

#[test]
fn a_keys_command_types_into_the_pane() {
    run(|| async {
        let mut h = Harness::start().await;
        h.ready().await;
        let root = h.core.root().to_path_buf();
        ctrl_w_runs(&mut h, "keys", "ctrl+d");
        h.typed(
            "stty raw -echo; echo raw-$((4+5)); head -c1 | od -An -tx1 > key.txt; stty sane; echo sane-$((4+6))\r",
        )
        .await;
        h.until("raw mode", |h| h.screen().contains("raw-9")).await;
        ctrl_w(&mut h).await;
        let text = until_file(&mut h, &root.join("key.txt"), "the key byte", |t| {
            !t.trim().is_empty()
        })
        .await;
        assert_eq!(text.trim(), "04");
        h.until("canonical mode again", |h| h.screen().contains("sane-10"))
            .await;
        assert_eq!(h.doc().addresses().len(), 1);
        h.typed("echo still-$((2+3))\r").await;
        h.until("the shell to answer", |h| h.screen().contains("still-5"))
            .await;
    });
}

#[test]
fn a_keys_command_closes_a_tab_right_after_typing() {
    run(|| async {
        let mut h = Harness::start().await;
        h.ready().await;
        let first = h.focused_address().expect("a first pane");
        ctrl_w_runs(&mut h, "keys", "ctrl+d");
        let second = second_tab(&mut h).await;
        h.typed("x").await;
        h.press(KeyCode::Backspace, KeyModifiers::NONE).await;
        let pressed = std::time::Instant::now();
        ctrl_w(&mut h).await;
        h.until("the second tab to close", |h| {
            !h.doc().addresses().contains(&second)
        })
        .await;
        let took = pressed.elapsed();
        assert!(
            took < std::time::Duration::from_millis(1500),
            "the tab took {took:?} to close"
        );
        h.until("the first tab", |h| {
            h.focused_address().as_deref() == Some(first.as_str())
        })
        .await;
    });
}

fn keys_command_loads(spelling: &str) -> bool {
    let text = format!(
        "[[keys.command]]\nkey = \"ctrl+w\"\ntype = \"keys\"\ncommand = {}\n",
        toml_string(spelling)
    );
    let loaded = config::Config::parse(&text, std::path::Path::new("/"));
    !loaded.config.keymap().keymap.commands().is_empty()
}

/// Whether vt types this key into a pane in every keyboard mode, and every modifier
/// of it counts in at least one mode. Shift on a shifted character (`shift+!`) is
/// already part of the character.
fn encodable(combo: config::KeyCombo) -> bool {
    // A control character is not a key on a keyboard: `ctrl+d` or `enter` names it.
    // vt encodes most of them, but drops modifiers on some (`super+\u{0}`).
    if matches!(combo.code, KeyCode::Char(c) if c.is_control()) {
        return false;
    }
    let modes: [&[u8]; 3] = [b"", b"\x1b[=1u", b"\x1b[=31u"];
    let bytes = |modifiers: KeyModifiers| {
        modes
            .iter()
            .map(|mode| {
                let mut t = vt::Terminal::new(10, 2, vt::Options::default()).expect("a terminal");
                t.feed(mode);
                t.key(&vt::typed_key(combo.code, modifiers))
            })
            .collect::<Vec<_>>()
    };
    let all = bytes(combo.modifiers);
    if all.iter().any(Vec::is_empty) {
        return false;
    }
    combo.modifiers.iter().all(|flag| {
        let without = combo.modifiers.difference(flag);
        let implied = vt::typed_key(combo.code, without).modifiers.contains(flag);
        implied || bytes(without) != all
    })
}

/// Super on a character without ctrl. On macOS legacy mode sends nothing for it
/// (libghostty's `key_encode.zig`: "command+keys do not encode text"), and elsewhere it
/// drops the super, so config refuses it on every platform. This test runs the encoder
/// of one platform only, so it names the class.
fn super_on_text(combo: config::KeyCombo) -> bool {
    matches!(combo.code, KeyCode::Char(_))
        && combo.modifiers.contains(KeyModifiers::SUPER)
        && !combo.modifiers.contains(KeyModifiers::CONTROL)
}

#[test]
fn a_keys_command_loads_only_keys_that_vt_can_type() {
    let mut keys: Vec<String> = (0x21u8..0x7f)
        .map(|b| char::from(b).to_string())
        .filter(|k| k != "+")
        .collect();
    keys.extend(["é", "ü"].map(String::from));
    keys.extend((0u8..0x20).chain([0x7f]).map(|b| char::from(b).to_string()));
    keys.extend(
        [
            "space",
            "enter",
            "return",
            "esc",
            "escape",
            "tab",
            "backspace",
            "bs",
            "left",
            "right",
            "up",
            "down",
            "minus",
            "comma",
            "period",
            "slash",
            "backslash",
            "quote",
            "double_quote",
            "semicolon",
            "colon",
            "percent",
            "ampersand",
            "backtick",
            "plus",
        ]
        .map(String::from),
    );
    keys.extend((0..=30).map(|n| format!("f{n}")));
    let modifiers = [
        "",
        "shift+",
        "ctrl+",
        "alt+",
        "super+",
        "cmd+",
        "hyper+",
        "meta+",
        "option+",
        "ctrl+shift+",
        "ctrl+alt+",
        "alt+shift+",
        "ctrl+super+",
        "ctrl+hyper+",
        "shift+super+",
        "alt+super+",
    ];
    let mut spellings: Vec<String> = modifiers
        .iter()
        .flat_map(|m| keys.iter().map(move |k| format!("{m}{k}")))
        .collect();
    spellings.extend(["+", "ctrl++", "hyper++"].map(String::from));
    let mut wrong = Vec::new();
    let mut checked = 0;
    for spelling in &spellings {
        let Some(combo) = config::KeyCombo::parse(spelling) else {
            continue;
        };
        checked += 1;
        let loads = keys_command_loads(spelling);
        let types = encodable(combo) && !super_on_text(combo);
        if loads != types {
            wrong.push(format!("{spelling}: loads {loads}, vt types it {types}"));
        }
    }
    assert!(checked > 1500, "{checked}");
    assert!(
        wrong.is_empty(),
        "{} of {checked}:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
