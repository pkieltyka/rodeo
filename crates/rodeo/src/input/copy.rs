use crossterm::event::{KeyCode, KeyEvent};
use vt::CopyAction;

use crate::app::App;
use crate::overlay::TextField;
use crate::view::{Drag, Mode, MouseSelection, Prompt};

impl App {
    pub(super) fn copy_key(&mut self, key: KeyEvent) {
        let Some(copy) = self.view.copy.as_mut() else {
            self.view.mode = Mode::Terminal;
            return;
        };
        let Some(pane) = self.panes.get_mut(&copy.address) else {
            self.view.copy = None;
            self.view.mode = Mode::Terminal;
            return;
        };
        if let Some(prompt) = copy.prompt.as_mut() {
            match key.code {
                KeyCode::Esc => copy.prompt = None,
                KeyCode::Enter => {
                    let query = prompt.field.text().to_owned();
                    let direction = prompt.direction;
                    copy.prompt = None;
                    copy.mode.find(&mut pane.term, &query, direction);
                    if copy.mode.is_selecting() {
                        end_mouse_selection(&mut self.view.selection, &mut self.view.drag);
                    }
                }
                _ => {
                    prompt.field.key(&key);
                }
            }
            return;
        }
        if self.keymap.is_prefix(key) {
            self.view.mode = Mode::Prefix;
            return;
        }
        match copy.mode.key(&mut pane.term, &key) {
            CopyAction::None => {}
            CopyAction::Redraw => {
                // One selection is live at a time, as in Herdr: a key that moves or
                // starts the copy-mode selection replaces a mouse selection, and esc
                // clears both.
                if copy.mode.is_selecting() || key.code == KeyCode::Esc {
                    end_mouse_selection(&mut self.view.selection, &mut self.view.drag);
                }
            }
            CopyAction::Prompt(direction) => {
                copy.prompt = Some(Prompt {
                    direction,
                    field: TextField::default(),
                });
            }
            CopyAction::Copy(selection) => {
                let live = self
                    .view
                    .selection
                    .take()
                    .filter(|s| s.visible && s.address == copy.address)
                    .map(|s| s.selection);
                end_mouse_selection(&mut self.view.selection, &mut self.view.drag);
                let text = live
                    .or(selection)
                    .map(|s| pane.term.selection_text(&s))
                    .unwrap_or_default();
                self.view.copy = None;
                self.view.mode = Mode::Terminal;
                self.copied(&text);
            }
            CopyAction::Exit => {
                self.view.copy = None;
                end_mouse_selection(&mut self.view.selection, &mut self.view.drag);
                self.view.mode = Mode::Terminal;
            }
        }
    }
}

/// Ends a mouse selection and the drag that is still making it, so a later
/// button release cannot bring it back once copy-mode keys own the selection.
fn end_mouse_selection(selection: &mut Option<MouseSelection>, drag: &mut Option<Drag>) {
    *selection = None;
    if matches!(drag, Some(Drag::Select { .. })) {
        *drag = None;
    }
}
