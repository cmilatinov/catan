//! The forms that open an online game: a name to host, or a name and the host's address
//! to join. A failed attempt shows its reason here, with what was typed still in place.

use std::net::{Ipv4Addr, SocketAddr};

use calyx_engine::ui::{Element, TextField, UiContext, UiRect};

use crate::online::NAME_MAX_CHARS;
use crate::online_session::{parse_address, Launch, Opening, DEFAULT_PORT};

use super::super::gamepad::MenuInput;
use super::super::screens::{FooterAction, Screen, BUTTON_HEIGHT, DIALOG_PADDING};
use super::super::style::{FOREGROUND, LABEL, NOTE, TITLE};

pub(in super::super) const BACK: &str = "online-back";
pub(in super::super) const SUBMIT: &str = "online-submit";
const NAME: &str = "online-name";
const ADDRESS: &str = "online-address";

/// Room for an IPv6 address with its port.
const ADDRESS_MAX_CHARS: usize = 48;
const ADDRESS_PROBLEM: &str = "That is not an address like 192.168.1.20:7878.";

const WIDTH: f32 = 420.0;
const FIELDS_TOP: f32 = 58.0;
const FIELD_STEP: f32 = 42.0;
const FIELD_HEIGHT: f32 = 34.0;
const FIELD_LEFT: f32 = 110.0;
const LINE_HEIGHT: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FormKind {
    Host,
    Join,
}

/// What the player typed to host or join. Both forms share the name.
pub(super) struct OnlineForm {
    name: String,
    address: String,
    /// Where hosting opens its lobby.
    host_on: SocketAddr,
    problem: Option<Problem>,
}

/// Why the form did not lead to a lobby.
struct Problem {
    line: String,
    /// Whether the same attempt may work later, so the form offers it again.
    retry: bool,
}

impl Default for OnlineForm {
    fn default() -> Self {
        Self {
            name: String::new(),
            address: String::new(),
            host_on: SocketAddr::new(Ipv4Addr::UNSPECIFIED.into(), DEFAULT_PORT),
            problem: None,
        }
    }
}

impl OnlineForm {
    /// Fills in the form `launch` stands for. Playing with Steam friends has none.
    pub(super) fn fill(&mut self, launch: &Launch) {
        match launch.opening {
            Opening::Host { address } => self.host_on = address,
            Opening::Join { address } => self.address = address.to_string(),
            Opening::HostSteam | Opening::JoinSteam { .. } => return,
        }
        self.name.clone_from(&launch.name);
    }

    /// Shows why the attempt failed, and offers it again.
    pub(super) fn show_failure(&mut self, line: String) {
        self.problem = Some(Problem { line, retry: true });
    }

    #[cfg(test)]
    pub(super) fn problem(&self) -> Option<&str> {
        self.problem.as_ref().map(|problem| problem.line.as_str())
    }

    pub(super) fn clear_problem(&mut self) {
        self.problem = None;
    }

    /// Takes what was typed, and returns the game to open once the player asks for it, with the
    /// button or with Enter in a field.
    pub(super) fn update(&mut self, kind: FormKind, input: &MenuInput<'_>) -> Option<Launch> {
        if let Some(name) = input.input.hud_text(NAME) {
            name.clone_into(&mut self.name);
        }
        if let Some(address) = input.input.hud_text(ADDRESS) {
            address.clone_into(&mut self.address);
        }
        let entered = [NAME, ADDRESS]
            .iter()
            .any(|field| input.input.hud_submitted(field).is_some());
        if !entered && !input.clicked(SUBMIT) {
            return None;
        }
        match self.launch(kind) {
            Ok(launch) => {
                self.clear_problem();
                Some(launch)
            }
            Err(problem) => {
                self.problem = Some(Problem {
                    line: problem.to_owned(),
                    retry: false,
                });
                None
            }
        }
    }

    /// The game the form asks for, or what is wrong with what was typed.
    fn launch(&self, kind: FormKind) -> Result<Launch, &'static str> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err("Type your name first.");
        }
        let opening = match kind {
            FormKind::Host => Opening::Host {
                address: self.host_on,
            },
            FormKind::Join => Opening::Join {
                address: self.host_address()?,
            },
        };
        Ok(Launch {
            opening,
            name: name.to_owned(),
            start_at: None,
        })
    }

    fn host_address(&self) -> Result<SocketAddr, &'static str> {
        if self.address.trim().is_empty() {
            return Err("Type the address the host's lobby shows.");
        }
        parse_address(&self.address)
            .filter(|address| !address.ip().is_unspecified() && address.port() != 0)
            .ok_or(ADDRESS_PROBLEM)
    }

    pub(super) fn hud(&self, ui: &UiContext, viewport: UiRect, kind: FormKind) -> Element {
        let fields = match kind {
            FormKind::Host => 1.0,
            FormKind::Join => 2.0,
        };
        let note = FIELDS_TOP + FIELD_STEP * fields;
        let buttons = note + LINE_HEIGHT + 8.0;
        let height = buttons + BUTTON_HEIGHT + DIALOG_PADDING;
        let mut screen = Screen::beside_board(ui, viewport, WIDTH, height);
        screen.frame(WIDTH, height);
        let title = match kind {
            FormKind::Host => "Host online",
            FormKind::Join => "Join online",
        };
        let inner = WIDTH - 2.0 * DIALOG_PADDING;
        screen.text([DIALOG_PADDING, 16.0, inner, LINE_HEIGHT], title, TITLE);
        let name = TextField::new(NAME, self.name.as_str())
            .placeholder("Your name")
            .max_chars(NAME_MAX_CHARS);
        field(&mut screen, FIELDS_TOP, "Name", name);
        if kind == FormKind::Join {
            let address = TextField::new(ADDRESS, self.address.as_str())
                .placeholder("192.168.1.20:7878")
                .max_chars(ADDRESS_MAX_CHARS);
            field(&mut screen, FIELDS_TOP + FIELD_STEP, "Address", address);
        }
        self.note(
            &mut screen,
            [DIALOG_PADDING, note, inner, LINE_HEIGHT],
            kind,
        );
        let label = match kind {
            _ if self.problem.as_ref().is_some_and(|problem| problem.retry) => "Try again",
            FormKind::Host => "Open lobby",
            FormKind::Join => "Join",
        };
        let actions = [
            FooterAction::secondary("Back", Some(BACK)),
            FooterAction::primary(label, Some(SUBMIT)),
        ];
        screen.footer(WIDTH, buttons, &[], &actions);
        screen.build()
    }

    /// What went wrong, or what the form does.
    fn note(&self, screen: &mut Screen<'_>, rect: [f32; 4], kind: FormKind) {
        match (&self.problem, kind) {
            (Some(problem), _) => {
                screen.text(rect, problem.line.as_str(), NOTE.colored(FOREGROUND))
            }
            (None, FormKind::Host) => {
                let line = format!("Opens a lobby on port {}.", self.host_on.port());
                screen.text(rect, line, NOTE);
            }
            (None, FormKind::Join) => {
                screen.text(rect, "The host's lobby shows its address.", NOTE);
            }
        }
    }
}

fn field(screen: &mut Screen<'_>, top: f32, label: &str, field: TextField) {
    let label_width = FIELD_LEFT - DIALOG_PADDING;
    screen.text(
        [DIALOG_PADDING, top, label_width, FIELD_HEIGHT],
        label,
        LABEL,
    );
    let width = WIDTH - DIALOG_PADDING - FIELD_LEFT;
    screen.text_field([FIELD_LEFT, top, width, FIELD_HEIGHT], field);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(name: &str, address: &str) -> OnlineForm {
        OnlineForm {
            name: name.to_owned(),
            address: address.to_owned(),
            ..Default::default()
        }
    }

    #[test]
    fn hosting_needs_only_a_name() {
        let launch = form(" Ann ", "").launch(FormKind::Host).unwrap();
        assert_eq!(launch.name, "Ann");
        let address = "0.0.0.0:7878".parse().unwrap();
        assert_eq!(launch.opening, Opening::Host { address });
        assert!(form("  ", "").launch(FormKind::Host).is_err());
    }

    #[test]
    fn joining_takes_an_address_with_or_without_its_port() {
        for typed in ["127.0.0.1", " 127.0.0.1:7878 "] {
            let launch = form("Bob", typed).launch(FormKind::Join).unwrap();
            let address = "127.0.0.1:7878".parse().unwrap();
            assert_eq!(launch.opening, Opening::Join { address });
        }
    }

    #[test]
    fn joining_says_what_is_wrong_with_the_address() {
        let problem = |typed| form("Bob", typed).launch(FormKind::Join).unwrap_err();
        assert_eq!(problem(" "), "Type the address the host's lobby shows.");
        for typed in [
            "ann's pc",
            "127.0.0",
            "127.0.0.1:99999",
            "0.0.0.0",
            "127.0.0.1:0",
        ] {
            assert_eq!(problem(typed), ADDRESS_PROBLEM, "{typed}");
        }
    }
}
