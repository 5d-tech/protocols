//! The boundary with the page. The page (web/app.js) owns the scene protocol
//! and talks to the agent; the game owns the world. Keep it that way: the
//! agent is never in the frame loop.
//!
//! The page calls `gameCommand(text)` with a tiny colon command language:
//!
//! - `options:N`: lay out N pillars, one per option (0-6);
//! - `pick:I` / `pick:none`: highlight pillar I, or none;
//! - `mode:thinking` / `mode:clear`: the agent is working, or not.
//!
//! The game calls back `window.gameEvent(json)` with `{"type":"ready"}` once,
//! and with anything else the page should know (`{"type":"…", …}`).
//!
//! Add commands here, in `Inbox::read`, and test them in `tests` below.

use std::cell::RefCell;

use bevy::prelude::*;

use crate::Mode;

thread_local! {
    // Bevy runs on the page's one thread on the web, so a thread-local queue
    // is the whole hand-off between JavaScript and the ECS.
    static PENDING: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

#[cfg(target_arch = "wasm32")]
mod web {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(js_name = gameCommand)]
    pub fn game_command(command: String) {
        super::PENDING.with(|pending| pending.borrow_mut().push(command));
    }

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = gameEvent)]
        pub fn event(json: &str);
    }
}

/// Commands from the page, collected once per frame. Systems `take()` what
/// they handle, so each command acts once.
#[derive(Resource, Default, Debug)]
pub struct Inbox {
    pub options: Option<usize>,
    /// `Some(None)` clears the highlight.
    pub pick: Option<Option<usize>>,
    pub mode: Option<Mode>,
}

impl Inbox {
    fn read(&mut self, command: &str) {
        let mut parts = command.split(':');
        match (parts.next(), parts.next(), parts.next()) {
            (Some("options"), Some(n), None) => {
                if let Ok(n) = n.parse::<usize>() {
                    self.options = Some(n.min(6));
                }
            }
            (Some("pick"), Some("none"), None) => self.pick = Some(None),
            (Some("pick"), Some(i), None) => {
                if let Ok(i) = i.parse() {
                    self.pick = Some(Some(i));
                }
            }
            (Some("mode"), Some("thinking"), None) => self.mode = Some(Mode::Thinking),
            (Some("mode"), Some("clear"), None) => self.mode = Some(Mode::Clear),
            _ => {} // Unknown commands are ignored, never a panic.
        }
    }
}

pub fn receive(mut inbox: ResMut<Inbox>) {
    PENDING.with(|pending| {
        for command in pending.borrow_mut().drain(..) {
            inbox.read(&command);
        }
    });
}

/// Tells the page something happened. Does nothing in a native build, so
/// `cargo run` works for fast iteration on the world.
pub fn send_event(json: &str) {
    #[cfg(target_arch = "wasm32")]
    web::event(json);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = json;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_read_and_bad_ones_ignored() {
        let mut inbox = Inbox::default();
        for command in ["options:3", "pick:1", "mode:thinking", "options:x", "nonsense:1", "pick"] {
            inbox.read(command);
        }
        assert_eq!(inbox.options, Some(3));
        assert_eq!(inbox.pick, Some(Some(1)));
        assert_eq!(inbox.mode, Some(Mode::Thinking));
        inbox.read("pick:none");
        assert_eq!(inbox.pick, Some(None));
        inbox.read("options:99");
        assert_eq!(inbox.options, Some(6));
    }
}
