mod common;

use std::rc::Rc;

use common::{Harness, run};
use config::Action;
use crossterm::event::{KeyCode, KeyModifiers};

const ON: &str =
    "[ui]\nconfirm_close = false\nprompt_new_tab_name = false\nshow_folder_on_tabs = true\n";

fn labels(h: &Harness) -> Vec<String> {
    let tabs = h.app().snapshot().tabs;
    tabs.into_iter().map(|t| t.label).collect()
}

async fn until_labels(h: &mut Harness, want: &[&str]) {
    h.until(&format!("the labels {want:?}"), |h| labels(h) == want)
        .await;
}

/// Waits until a pane other than `old` has the focus and shows its prompt.
async fn until_new_shell(h: &mut Harness, old: &str) {
    h.until("a prompt in the new pane", |h| {
        h.focused().is_some_and(|pane| pane != old)
            && h.focused_address()
                .is_some_and(|a| h.app().panes.contains(&a) && h.pane_text(&a).contains('$'))
    })
    .await;
}

#[test]
fn unnamed_tabs_show_the_folder_of_the_focused_pane() {
    run(|| async {
        let mut h = Harness::with_config(ON).await;
        h.ready().await;
        h.typed("mkdir api web && cd api\r").await;
        until_labels(&mut h, &["1:api"]).await;
        h.until("the folder on screen", |h| h.screen().contains("1:api"))
            .await;

        let first = h.focused().expect("a pane");
        h.prefix_char('v').await;
        until_new_shell(&mut h, &first).await;
        let second = h.focused().expect("the new pane");
        h.typed("cd ../web\r").await;
        until_labels(&mut h, &["1:web"]).await;
        h.app_mut().focus_pane(&first);
        assert_eq!(labels(&h), ["1:api"], "the label follows the focus");
        h.app_mut().focus_pane(&second);

        h.prefix_char('c').await;
        until_new_shell(&mut h, &second).await;
        until_labels(&mut h, &["1:web", "2:web"]).await;
        h.typed("cd ../api\r").await;
        until_labels(&mut h, &["1:web", "2:api"]).await;

        h.app_mut().run_action(Action::PreviousTab);
        h.app_mut().run_action(Action::CloseTab);
        until_labels(&mut h, &["1:api"]).await;
    });
}

#[test]
fn folders_are_never_saved_and_names_win() {
    run(|| async {
        let mut h = Harness::with_config(ON).await;
        h.ready().await;
        h.typed("mkdir api && cd api\r").await;
        until_labels(&mut h, &["1:api"]).await;

        let address = h.focused_address().expect("a terminal");
        h.until("the plain where label", |h| {
            h.app()
                .terminals
                .get(&address)
                .and_then(|t| t.label("where"))
                .is_some_and(|place| place.ends_with(" / 1"))
        })
        .await;
        h.app_mut().run_action(Action::RenameTab);
        h.press(KeyCode::Enter, KeyModifiers::NONE).await;
        h.settle().await;
        let (doc, _) = h.stored().await;
        let tab = &doc.spaces[0].tabs[0];
        assert_eq!(tab.name, "", "an unchanged name stays empty");

        let id = tab.id.clone();
        h.app_mut()
            .edit(None, Rc::new(move |doc| doc.rename_tab(&id, "notes")));
        until_labels(&mut h, &["notes"]).await;
    });
}

#[test]
fn folders_are_off_by_default() {
    run(|| async {
        let mut h = Harness::start().await;
        h.ready().await;
        h.typed("mkdir api && cd api\r").await;
        let pane = h.focused().expect("a pane");
        h.until("the folder", |h| {
            h.app()
                .live_cwd(&pane)
                .is_some_and(|cwd| cwd.ends_with("/api"))
        })
        .await;
        assert_eq!(labels(&h), ["1"]);
    });
}
