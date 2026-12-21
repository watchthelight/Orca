// <wtl> project: orca | file: crates/interface/src/screens/installation.rs | author: watchthelight </wtl>
//! Optional installation on the first intro page and Home (ui/Installation.svelte).

use orca_ui::anim::{Key, key};
use orca_ui::icon::Icon;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Live, Look, Node, solid};

use super::settings_panes::words;
use crate::controls::Ui;
use crate::theme::{space, text};
use crate::widgets::{Button, Kind, button};

pub const INSTALL: Key = key("installation.install");
pub const CHECK: Key = key("installation.check");
pub const REMOVE: Key = key("installation.remove");

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum CopyState {
    /// No controls until the read succeeds. A debug build stays here.
    #[default]
    Hidden,
    Portable,
    Installed(String),
}

#[derive(Clone, Debug, Default)]
pub struct Installation {
    pub copy: CopyState,
    pub busy: bool,
    pub notice: Option<String>,
}

impl Installation {
    pub fn controls(&self, ui: &mut Ui, footer: bool) -> Option<Node> {
        let mut row = match &self.copy {
            CopyState::Hidden if self.notice.is_none() => return None,
            CopyState::Hidden => Node::default(),
            CopyState::Portable => {
                let kind = if footer { Kind::Quiet } else { Kind::Line };
                button(
                    ui,
                    Button::new(INSTALL, "install-orca", kind, "Install Orca (optional)")
                        .icon(Icon::Update)
                        .disabled(self.busy),
                )
            }
            CopyState::Installed(version) => {
                let label = format!("Installed copy {version}");
                let font = text::META.weight(600.0).tabular();
                let mut version =
                    Node::text(ui.fonts.shape(&label, &font), font.line, ui.theme.fg_soft);
                version.style.margin.right = length(space::S3 - space::S1);
                let rule = Node::new(Style {
                    size: Size { width: length(1.0), height: length(font.line) },
                    ..Style::default()
                })
                .look(Look { ground: Some(solid(ui.theme.rule)), ..Look::default() });
                let check = button(
                    ui,
                    Button::new(CHECK, "check-installed", Kind::Quiet, words::CHECK_UPDATES)
                        .disabled(self.busy),
                );
                let remove = button(
                    ui,
                    Button::new(REMOVE, "uninstall", Kind::Quiet, "Uninstall").disabled(self.busy),
                );
                Node::new(Style {
                    display: Display::Flex,
                    align_items: AlignItems::CENTER,
                    justify_content: JustifyContent::CENTER,
                    flex_wrap: FlexWrap::Wrap,
                    gap: Size { width: length(space::S1), height: length(space::S1) },
                    ..Style::default()
                })
                .name("installed")
                .access(accesskit::Role::Group, label)
                .children([version, rule, check, remove])
            }
        };
        if !footer {
            row.style.margin.top = length(space::S3);
        }
        let Some(message) = &self.notice else { return Some(row) };
        let mut status = Node::new(Style {
            display: Display::Block,
            size: Size { width: length(320.0), height: auto() },
            max_size: Size { width: auto(), height: length(80.0) },
            ..Style::default()
        })
        .name("installation-notice")
        .access(accesskit::Role::Status, message)
        .live(Live::Polite)
        .scrolls(0.0)
        .scrollbar(ui.theme.rule)
        .child(Node::paragraph(message, text::META, ui.theme.fg_soft, Align::Center));
        if footer {
            status.style.position = Position::Absolute;
            status.style.inset.bottom = percent(1.0);
            status.style.margin.bottom = length(space::S1);
        }
        Some(
            Node::new(Style {
                position: Position::Relative,
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::CENTER,
                gap: Size { width: zero(), height: length(space::S2) },
                ..Style::default()
            })
            .name("installation")
            .children([row, status]),
        )
    }
}
