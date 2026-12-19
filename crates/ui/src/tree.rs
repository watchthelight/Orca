// <wtl> project: orca | file: crates/ui/src/tree.rs | author: watchthelight </wtl>
//! A screen as a tree of boxes, laid out by Taffy from styles written as the style sheet
//! writes them, and painted in document order the way the browser paints a page without
//! layers: each box's shadow, ground and border, then what is in it, then its children.
//!
//! Lengths are CSS pixels. The browser keeps lengths in 64ths of a pixel and cuts what does
//! not fit downward; the places where that shows (a centered label) are cut the same way here
//! when the text is drawn ([`crate::text::snap`]).

use skia_safe as sk;
use taffy::prelude::*;

use crate::anim::Key;
use crate::icon::Icon;
use crate::shape::{CORNER_K, CORNER_SCALE, ROUND, Rounded, curvature};
use std::cell::RefCell;

use crate::text::{Fonts, Shaped, Style as TextStyle};

pub use taffy;

/// How a box's corners are drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Corners {
    /// Plain round corners of this radius.
    Round(f32),
    /// Orca's corner (styles/ui.css, `.corner`): a superellipse on a radius half as large
    /// again as this design radius. Top left, top right, bottom right, bottom left.
    Orca([f32; 4]),
}

impl Corners {
    /// Orca's corner with one design radius at every corner.
    pub const fn orca(radius: f32) -> Self {
        Corners::Orca([radius; 4])
    }

    fn rounded(&self, rect: sk::Rect) -> (Rounded, f32) {
        match *self {
            Corners::Round(r) => (Rounded::uniform(rect, r), ROUND),
            Corners::Orca(radii) => {
                (Rounded::new(rect, radii.map(|r| r * CORNER_SCALE)), curvature(CORNER_K))
            }
        }
    }
}

/// A shadow under a box, `box-shadow: x y blur colour`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub colour: sk::Color4f,
}

/// What a box looks like, apart from what is in it.
#[derive(Clone, Debug)]
pub struct Look {
    pub ground: Option<sk::Paint>,
    /// A border all round, of this width and colour.
    pub border: Option<(f32, sk::Color4f)>,
    pub corners: Corners,
    pub shadow: Option<Shadow>,
    /// The box and all in it drawn at this opacity.
    pub opacity: f32,
    /// The box and all in it drawn at this scale, about the box's middle.
    pub scale: f32,
    /// Where the scale is about, as a share of the box: (0.5, 0.5) is the middle,
    /// (1.0, 0.0) the top right corner (`transform-origin`).
    pub pivot: (f32, f32),
    /// The box and all in it moved by this much, in pixels, on paper only: its layout and
    /// what a pointer finds stay where they were (`translate`).
    pub shift: (f32, f32),
    /// The box and all in it are drawn from a whole pixel: the browser puts a positioned layer
    /// (a popover, a chip) on the pixel grid and keeps fractions only inside it.
    pub snap: bool,
    /// The box and all in it blurred by this many pixels (`filter: blur(Npx)`): drawn in a
    /// layer of its own, the blur reaching past the box's edge as the browser's does.
    pub blur: f32,
    /// What is behind the box, in its shape, blurred by this many pixels before its ground is
    /// laid on (`backdrop-filter: blur(Npx)`).
    pub backdrop: f32,
    /// The box and all in it are drawn in a compositor layer of their own, smoothed by
    /// coverage, with text in gray: what the browser does for a box with a `backdrop-filter`
    /// over it and for a part that is its own layer.
    pub layer: bool,
    /// An outline round the box: width, distance out from its edge, colour
    /// (`outline: 2px solid; outline-offset: 2px`, the focus mark). It follows the corners.
    pub outline: Option<(f32, f32, sk::Color4f)>,
    /// The box and all in it are drawn in a layer that is opaque all through, so text is
    /// drawn with ClearType's colour fringes ([`crate::layer::lcd`]). Set on a screen's root.
    pub lcd: bool,
    /// The box stands on a whole pixel, and what is in it keeps its place in the box: the
    /// compositor puts a layer of its own (a popover, with its transition) on a whole pixel
    /// and the fraction its place had is not drawn.
    pub whole: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            ground: None,
            border: None,
            corners: Corners::Round(0.0),
            shadow: None,
            opacity: 1.0,
            scale: 1.0,
            pivot: (0.5, 0.5),
            shift: (0.0, 0.0),
            snap: false,
            blur: 0.0,
            backdrop: 0.0,
            layer: false,
            outline: None,
            lcd: false,
            whole: false,
        }
    }
}

/// A picture drawn into a box by the code that made the tree.
pub type Drawing = Box<dyn Fn(&sk::Canvas, sk::Rect)>;

/// Where the lines of a paragraph stand in its box (`text-align`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

/// What is in a box.
#[derive(Default)]
pub enum Content {
    #[default]
    Nothing,
    /// One line of text, its line box as tall as the box.
    Text { shaped: Shaped, colour: sk::Color4f },
    /// An icon as large as the box.
    Icon { icon: Icon, colour: sk::Color4f },
    /// A block of text that breaks into lines to fit its box (`p`, a note, a message).
    Paragraph {
        text: String,
        style: TextStyle,
        colour: sk::Color4f,
        align: Align,
        lines: RefCell<Vec<Shaped>>,
        /// `-webkit-line-clamp`: the most lines shown, the last cut with an ellipsis.
        max_lines: Option<usize>,
        /// The ellipsis after the last line, when the text was cut.
        tail: RefCell<Option<Shaped>>,
    },
    /// One line that is cut with an ellipsis when its box is narrower than it (`overflow: hidden;
    /// text-overflow: ellipsis; white-space: nowrap`): the kept text and the ellipsis, or none
    /// when it fits.
    Ellipsis {
        text: String,
        style: TextStyle,
        shaped: Shaped,
        colour: sk::Color4f,
        cut: RefCell<Option<(Shaped, Shaped)>>,
    },
    /// Anything else.
    Draw(Drawing),
}

impl std::fmt::Debug for Content {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Content::Nothing => write!(f, "Nothing"),
            Content::Text { shaped, .. } => write!(f, "Text({})", shaped.width),
            Content::Ellipsis { text, .. } => write!(f, "Ellipsis({text:?})"),
            Content::Icon { icon, .. } => write!(f, "Icon({})", icon.name()),
            Content::Paragraph { text, .. } => write!(f, "Paragraph({text:?})"),
            Content::Draw(_) => write!(f, "Draw"),
        }
    }
}

/// One box of the tree: its look and what is in it, with a name for finding it again.
#[derive(Debug, Default)]
pub struct Item {
    pub name: &'static str,
    pub look: Look,
    pub content: Content,
    /// The key a pointer on this box is reported with: it is a control.
    pub key: Option<Key>,
    /// A press here moves the window (the title bar's free space).
    pub drag: bool,
    /// The box takes no pointer, and nothing in it does (`pointer-events: none`).
    pub inert: bool,
    /// What a screen reader is told of a control: its role and its name.
    pub access: Option<(accesskit::Role, String)>,
    /// The control cannot work now.
    pub disabled: bool,
    /// The control takes typing: spaces and Enter go to it, and the window's text input
    /// (and an input method) is on while it has the focus.
    pub editable: bool,
    /// What the control holds, for a screen reader: the text of a field.
    pub value: Option<String>,
    /// The box is in the top layer (a popover, a dialog): painted after everything else and
    /// asked first for the pointer, whatever its place in the tree.
    pub top: bool,
    /// The box in the top layer is still cut at the edge of the scrolling regions it lies in:
    /// it is above its neighbours and no more ([`Node::raised`]).
    pub raised: bool,
    /// What is in the box is cut at its edge (`overflow: clip`, or `auto` that scrolls).
    pub clip: bool,
    /// How far what is in the box is moved up: the place a scrolling region has been
    /// scrolled to, in pixels. A region at its top has 0.
    pub scroll: f32,
    /// The region draws the thin scroll bar when what is in it is taller than it is, in this
    /// colour, and loses the bar's width from its own while it does.
    pub scrollbar: Option<sk::Color4f>,
    /// The bar's width has been taken from the region's padding (done by `layout`).
    pub gutter: bool,
    /// A scrolling region shows the browser's own scroll bar while what is in it is taller
    /// than it is ([`paint_scrollbar`]).
    pub bar: bool,
    /// The box is a scrolling region: the window keeps its place, by the key of its name.
    pub region: bool,
    /// The control is a slider: a press on it is followed by `Event::Drag` until the button is
    /// let go, and the arrow, Home and End keys are its own.
    pub slider: bool,
    /// The control is a handle a part is carried by: a press on it is followed by
    /// Event::Carry until the button is let go, and it is not reached with the keyboard.
    pub carry: bool,
    /// A handle that the keyboard reaches all the same (`tabindex="0"`): Tab stops on it.
    pub tab: bool,
    /// Reached by a command and not by Tab (`tabindex="-1"`).
    pub untab: bool,
    /// The scrolling region the carried part lies in, by the key of its name: while the handle
    /// is held the window scrolls it when the pointer rests near its top or bottom edge.
    pub carry_in: Option<Key>,
    /// A pointer press and release on the control does nothing; a double click is told as
    /// `Event::Double` (`Node::double`). The keyboard activates it as any control.
    pub double: bool,
    /// The up and down arrows move the focus to the control before or after this one among
    /// those that have the same (`Node::walks`).
    pub walks: bool,
    /// The tooltip the browser shows for the box (`title=`): after the pointer rests on it.
    pub title: Option<String>,
    /// A screen reader is told the control is busy (`aria-busy`).
    pub busy: bool,
    /// The box is a modal dialog (`dialog.showModal()`): while it is there, the keyboard and a
    /// screen reader reach what is in it and nothing else.
    pub modal: bool,
    /// The rest of what a screen reader is told.
    pub speech: Speech,
}

/// How a live region is announced when its words change (`aria-live`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Live {
    /// Said when the screen reader is done with what it is saying.
    Polite,
    /// Said at once.
    Assertive,
}

/// What a screen reader is told of a box beyond its role and name: the states and words that
/// the page gives with `aria-describedby`, `aria-live`, `aria-pressed` and `aria-checked`,
/// `aria-valuetext`, `aria-expanded` and `aria-disabled`. Nothing here changes how the box
/// looks or works.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Speech {
    /// A longer account of the box, said after its name (`aria-describedby`).
    pub description: Option<String>,
    /// Its words are announced as they change (`aria-live`).
    pub live: Option<Live>,
    /// On or off, for a switch, a check or a toggle button (`aria-checked`, `aria-pressed`).
    pub toggled: Option<bool>,
    /// What its value is, in words (`aria-valuetext`).
    pub value_text: Option<String>,
    /// Open or shut, for what opens a menu or a panel (`aria-expanded`).
    pub expanded: Option<bool>,
    /// Said to be off while it keeps its place in the Tab order and still takes a press
    /// (`aria-disabled="true"`, which 2.5.6 used where a button explains itself in a title).
    pub off: bool,
}

/// A scrolling region as the window moves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    /// The key of the box's name: what the window keeps its place under.
    pub key: Key,
    /// Where the box is in the window.
    pub rect: sk::Rect,
    /// How far what is in it can be scrolled: 0 when it fits.
    pub max: f32,
}

/// A control as the keyboard and a screen reader see it.
#[derive(Clone, Debug)]
pub struct Control {
    pub key: Key,
    pub name: &'static str,
    pub rect: sk::Rect,
    pub access: Option<(accesskit::Role, String)>,
    pub editable: bool,
    pub value: Option<String>,
    /// The control cannot work now (`disabled`): it takes no pointer and no focus.
    pub disabled: bool,
    /// The control is a slider ([`Node::slider`]).
    pub slider: bool,
    /// The control is a handle to carry a part by ([`Node::carry`]).
    pub carry: bool,
    /// Tab stops on the handle ([`Node::tabbable`]).
    pub tab: bool,
    /// Tab passes the control by ([`Node::command_focus`]).
    pub untab: bool,
    /// The region the carried part lies in ([`Node::carry_in`]).
    pub carry_in: Option<Key>,
    /// A press and release does nothing, a double click is told ([`Node::double`]).
    pub double: bool,
    /// The arrows walk the focus along controls like this ([`Node::walks`]).
    pub walks: bool,
    /// The control is busy (`aria-busy`: its change waits for an answer).
    pub busy: bool,
    /// The control lies in a modal dialog ([`Node::modal`]).
    pub modal: bool,
    /// The rest of what a screen reader is told.
    pub speech: Speech,
    /// The key of the innermost scrolling region the control lies in.
    pub region: Option<Key>,
}

/// What is under the pointer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hit {
    /// The innermost control.
    pub key: Option<Key>,
    /// Whether the place moves the window.
    pub drag: bool,
    /// The place is inside a box of the top layer, though not on a control of it: a press there
    /// is a press inside the popover, not outside it.
    pub over_top: bool,
}

/// A screen's boxes.
#[derive(Debug)]
pub struct Tree {
    taffy: TaffyTree<Item>,
    root: NodeId,
    samples: usize,
}

/// A box under construction: its style and item, and its children.
#[derive(Debug, Default)]
pub struct Node {
    pub style: Style,
    pub item: Item,
    pub children: Vec<Node>,
}

impl Node {
    pub fn new(style: Style) -> Self {
        Self { style, ..Self::default() }
    }

    pub fn name(mut self, name: &'static str) -> Self {
        self.item.name = name;
        self
    }

    /// Makes the box a control, reported by this key.
    pub fn key(mut self, key: Key) -> Self {
        self.item.key = Some(key);
        self
    }

    /// What a screen reader is told of the box.
    pub fn access(mut self, role: accesskit::Role, label: impl Into<String>) -> Self {
        self.item.access = Some((role, label.into()));
        self
    }

    /// Makes the control one that takes typing, holding this text.
    pub fn editable(mut self, value: impl Into<String>) -> Self {
        self.item.editable = true;
        self.item.value = Some(value.into());
        self
    }

    /// Marks the control as one that cannot work now.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.item.disabled = disabled;
        self
    }

    /// Puts the box in the top layer.
    pub fn top(mut self) -> Self {
        self.item.top = true;
        self
    }

    /// Paints the box over its neighbours, as `z-index` does, but still cut at the edge of the
    /// scrolling regions it lies in, as the layer of a popover is not: a row carried through a
    /// list.
    pub fn raised(mut self) -> Self {
        self.item.top = true;
        self.item.raised = true;
        self
    }

    /// Makes the box a scrolling region: what is in it is cut at its edge and moved up by
    /// `offset` pixels. The still state of such a screen is its top, offset 0.
    pub fn scrolls(mut self, offset: f32) -> Self {
        self.item.clip = true;
        self.item.region = true;
        self.item.scroll = offset;
        self
    }

    /// Gives a scrolling region the bar the browser draws (`scrollbar-width: thin`).
    pub fn scrollbar(mut self, colour: sk::Color4f) -> Self {
        self.item.scrollbar = Some(colour);
        self
    }

    /// Gives a scrolling region the browser's scroll bar: the classic one of Windows, which
    /// Chromium draws when the page asks for no other (`overflow-y: auto`).
    pub fn classic_scrollbar(mut self) -> Self {
        self.item.bar = true;
        self
    }

    /// Makes the control a slider: it is told where the pointer is while a press on it is
    /// held, and the keys that move a slider are not taken by a scrolling region.
    pub fn slider(mut self) -> Self {
        self.item.slider = true;
        self
    }

    /// Makes the control a handle a part is carried by: it is told where the pointer is while a
    /// press on it is held (`Event::Carry`). The keyboard does not reach it.
    /// Makes the box a modal dialog: while it is up the keyboard reaches nothing outside it.
    pub fn modal(mut self) -> Self {
        self.item.modal = true;
        self
    }

    /// Makes a handle one the Tab key stops on as well.
    pub fn tabbable(mut self) -> Self {
        self.item.tab = true;
        self
    }

    /// Makes the control one a command can give the focus (`Command::Focus`) and Tab passes by:
    /// `tabindex="-1"`.
    pub fn command_focus(mut self) -> Self {
        self.item.untab = true;
        self
    }

    pub fn carry(mut self) -> Self {
        self.item.carry = true;
        self
    }

    /// The same, for a part that lies in the scrolling region of this name: while the handle
    /// is held and the pointer rests near an edge of the region, the window scrolls it
    /// (`pod/Queue.svelte`, `EDGE`, `EDGE_SPEED`).
    pub fn carry_in(mut self, region: &'static str) -> Self {
        self.item.carry = true;
        self.item.carry_in = Some(crate::anim::key(region));
        self
    }

    /// Makes a press on the box move the window.
    pub fn drag(mut self) -> Self {
        self.item.drag = true;
        self
    }

    /// The tooltip the browser shows while the pointer rests on the box (`title=`). An empty
    /// text is none.
    pub fn title(mut self, text: impl Into<String>) -> Self {
        let text = text.into();
        self.item.title = if text.trim().is_empty() { None } else { Some(text) };
        self
    }

    /// A longer account of the box for a screen reader, said after its name
    /// (`aria-describedby`).
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.item.speech.description = Some(text.into());
        self
    }

    /// Makes the box a live region: its words are said as they change (`aria-live`). Give it
    /// words with [`Node::access`]; the box need not be drawn or be a control.
    pub fn live(mut self, how: Live) -> Self {
        self.item.speech.live = Some(how);
        self
    }

    /// Tells a screen reader the box is on or off (`aria-checked`, `aria-pressed`).
    pub fn toggled(mut self, on: bool) -> Self {
        self.item.speech.toggled = Some(on);
        self
    }

    /// What the box's value is in words (`aria-valuetext`).
    pub fn value_text(mut self, text: impl Into<String>) -> Self {
        self.item.speech.value_text = Some(text.into());
        self
    }

    /// Tells a screen reader the box is open or shut (`aria-expanded`).
    pub fn expanded(mut self, open: bool) -> Self {
        self.item.speech.expanded = Some(open);
        self
    }

    /// Tells a screen reader the control is off now (`aria-disabled="true"`), while it stays in
    /// the Tab order and still takes a press, unlike [`Node::disabled`].
    pub fn said_off(mut self, off: bool) -> Self {
        self.item.speech.off = off;
        self
    }

    /// Tells a screen reader the control is busy while `busy` (`aria-busy="true"`).
    pub fn busy(mut self, busy: bool) -> Self {
        self.item.busy = busy;
        self
    }

    /// Makes a pointer press and release on the control do nothing, as a list row does, and a
    /// double click an `Event::Double`: Enter and Space still activate it.
    pub fn double(mut self) -> Self {
        self.item.double = true;
        self
    }

    /// Makes the up and down arrows move the focus from this control to the next or the
    /// previous of those that are marked so (the rows of a list).
    pub fn walks(mut self) -> Self {
        self.item.walks = true;
        self
    }

    /// Makes the box and all in it take no pointer.
    pub fn inert(mut self) -> Self {
        self.item.inert = true;
        self
    }

    pub fn look(mut self, look: Look) -> Self {
        self.item.look = look;
        self
    }

    /// The same box with a picture of its own drawn into it.
    pub fn with(mut self, draw: Drawing) -> Self {
        self.item.content = Content::Draw(draw);
        self
    }

    pub fn child(mut self, child: Node) -> Self {
        self.children.push(child);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = Node>) -> Self {
        self.children.extend(children);
        self
    }

    /// A line of text as an inline box: as wide as its advance and as tall as its line. The
    /// browser rounds the advance up to the next 64th of a pixel for the box, so that the text
    /// always fits in it (the footer of the home screen shows it: 53.04599 is laid out as
    /// 53.046875).
    pub fn text(shaped: Shaped, line: f32, colour: sk::Color4f) -> Self {
        let width = (shaped.width * 64.0).ceil() / 64.0;
        let style = Style {
            size: Size { width: length(width), height: length(line) },
            flex_shrink: 0.0,
            ..Style::default()
        };
        Self {
            style,
            item: Item { content: Content::Text { shaped, colour }, ..Item::default() },
            children: Vec::new(),
        }
    }

    /// A line of text that takes the width its place gives it and is cut with an ellipsis when
    /// it is wider (`text-overflow: ellipsis`). Its box is as tall as its line and as wide as
    /// the place lets it be, at most its text: in a row it shrinks, in a grid it stretches.
    pub fn ellipsis(
        text: impl Into<String>,
        fonts: &Fonts,
        style: TextStyle,
        colour: sk::Color4f,
    ) -> Self {
        let text = text.into();
        let shaped = fonts.shape(&text, &style);
        Self {
            style: Style {
                size: Size { width: auto(), height: length(style.line) },
                min_size: Size { width: zero(), height: auto() },
                flex_shrink: 1.0,
                ..Style::default()
            },
            item: Item {
                content: Content::Ellipsis { text, style, shaped, colour, cut: RefCell::new(None) },
                ..Item::default()
            },
            children: Vec::new(),
        }
    }

    /// A block of text that breaks into lines to fit the width it is given.
    pub fn paragraph(
        text: impl Into<String>,
        style: TextStyle,
        colour: sk::Color4f,
        align: Align,
    ) -> Self {
        Self {
            // A block of text takes the whole width of its line, as a `p` does.
            style: Style { size: Size { width: percent(1.0), height: auto() }, ..Style::default() },
            item: Item {
                content: Content::Paragraph {
                    text: text.into(),
                    style,
                    colour,
                    align,
                    lines: RefCell::new(Vec::new()),
                    max_lines: None,
                    tail: RefCell::new(None),
                },
                ..Item::default()
            },
            children: Vec::new(),
        }
    }

    /// A paragraph shown in at most `max` lines, the last cut with an ellipsis
    /// (`-webkit-line-clamp`). Other content is left as it is.
    pub fn clamped(mut self, max: usize) -> Self {
        if let Content::Paragraph { max_lines, .. } = &mut self.item.content {
            *max_lines = Some(max);
        }
        self
    }

    /// An icon `size` pixels square.
    pub fn icon(icon: Icon, size: f32, colour: sk::Color4f) -> Self {
        let style = Style {
            size: Size { width: length(size), height: length(size) },
            flex_shrink: 0.0,
            ..Style::default()
        };
        Self {
            style,
            item: Item { content: Content::Icon { icon, colour }, ..Item::default() },
            children: Vec::new(),
        }
    }

    /// A box of a fixed size with a picture of its own.
    pub fn drawing(width: f32, height: f32, draw: Drawing) -> Self {
        let style = Style {
            size: Size { width: length(width), height: length(height) },
            flex_shrink: 0.0,
            ..Style::default()
        };
        Self {
            style,
            item: Item { content: Content::Draw(draw), ..Item::default() },
            children: Vec::new(),
        }
    }
}

/// What can go wrong in building or laying out a tree: only Taffy's own errors.
pub type Error = taffy::TaffyError;

impl Tree {
    /// Builds the tree from its root.
    pub fn new(root: Node) -> Result<Self, Error> {
        let mut taffy = TaffyTree::new();
        // The browser keeps fractions of a pixel in layout and snaps only what it paints.
        taffy.disable_rounding();
        let root = add(&mut taffy, root)?;
        Ok(Self { taffy, root, samples: 4 })
    }

    /// Opaque layers must use the same working sample count as the frame.
    pub fn set_samples(&mut self, samples: usize) {
        self.samples = samples;
    }

    /// Lays the tree out in a window of this size. Paragraphs are broken into lines here, at
    /// the width each is given.
    pub fn layout(&mut self, fonts: &Fonts, width: f32, height: f32) -> Result<(), Error> {
        self.compute(fonts, width, height)?;
        // A list with a bar that holds more than it shows gives up the bar's width, which can
        // change how what is in it breaks into lines: the layout is done again.
        if self.grow_gutters(self.root)? {
            self.compute(fonts, width, height)?;
        }
        fonts.finish_layout();
        Ok(())
    }

    fn compute(&mut self, fonts: &Fonts, width: f32, height: f32) -> Result<(), Error> {
        self.taffy.compute_layout_with_measure(
            self.root,
            Size {
                width: AvailableSpace::Definite(width),
                height: AvailableSpace::Definite(height),
            },
            |inputs, _node, item, style| {
                taffy::compute_leaf_layout(
                    inputs,
                    style,
                    |_, _| 0.0,
                    |known, available| measure(fonts, known, available, item),
                )
            },
        )
    }

    /// How tall what is in a box is: the lowest edge of its children and its bottom padding.
    fn content_height(&self, node: NodeId) -> Result<f32, Error> {
        let mut lowest: f32 = 0.0;
        for child in self.taffy.children(node)? {
            let layout = self.taffy.layout(child)?;
            lowest = lowest.max(layout.location.y + layout.size.height);
        }
        Ok(lowest + self.taffy.layout(node)?.padding.bottom)
    }

    fn grow_gutters(&mut self, node: NodeId) -> Result<bool, Error> {
        let mut grew = false;
        let wants = self
            .taffy
            .get_node_context(node)
            .is_some_and(|item| item.scrollbar.is_some() && !item.gutter);
        if wants && self.content_height(node)? > self.taffy.layout(node)?.size.height + 0.01 {
            let mut style = self.taffy.style(node)?.clone();
            let right = style.padding.right.into_raw().value();
            style.padding.right = length(right + crate::scrollbar::WIDTH);
            self.taffy.set_style(node, style)?;
            if let Some(item) = self.taffy.get_node_context_mut(node) {
                item.gutter = true;
            }
            grew = true;
        }
        for child in self.taffy.children(node)? {
            grew |= self.grow_gutters(child)?;
        }
        Ok(grew)
    }

    /// Paints the tree.
    pub fn paint(&self, canvas: &sk::Canvas) -> Result<(), Error> {
        self.paint_node(canvas, None, self.root, sk::Point::default(), false)?;
        self.paint_top(canvas, None, self.root, sk::Point::default(), None)
    }

    /// Paints the tree as a screen is painted while it crosses into another: faded to
    /// `opacity` and blurred by `blur` pixels, in gray text. The picture is thrown away; this is
    /// for making the card build what such a frame needs before one is wanted.
    pub fn paint_crossing(
        &mut self,
        canvas: &sk::Canvas,
        opacity: f32,
        blur: f32,
    ) -> Result<(), Error> {
        let root = self.root;
        let was = self.taffy.get_node_context_mut(root).map(|item| {
            let was = item.look.clone();
            item.look.opacity = opacity;
            item.look.blur = blur;
            item.look.lcd = false;
            was
        });
        let result = self.paint(canvas);
        if let (Some(was), Some(item)) = (was, self.taffy.get_node_context_mut(root)) {
            item.look = was;
        }
        result
    }

    /// Finds the boxes of the top layer and paints them, in the order of the tree.
    fn paint_top(
        &self,
        canvas: &sk::Canvas,
        parent: Option<NodeId>,
        node: NodeId,
        origin: sk::Point,
        cut: Option<sk::Rect>,
    ) -> Result<(), Error> {
        let layout = self.taffy.layout(node)?;
        let at = origin + place(&self.taffy, parent, layout);
        let mut cut = cut;
        if let Some(item) = self.taffy.get_node_context(node) {
            if item.top {
                let saved = canvas.save();
                if item.raised
                    && let Some(cut) = cut
                {
                    canvas.clip_rect(snap_rect(cut), None, true);
                }
                let result = self.paint_node(canvas, parent, node, origin, true);
                canvas.restore_to_count(saved);
                return result;
            }
            if item.look.opacity <= 0.0 {
                return Ok(());
            }
            if item.clip {
                let rect = sk::Rect::from_xywh(at.x, at.y, layout.size.width, layout.size.height);
                cut = Some(match cut {
                    Some(outer) => {
                        let mut both = rect;
                        if both.intersect(outer) { both } else { sk::Rect::new_empty() }
                    }
                    None => rect,
                });
            }
        }
        for child in self.taffy.children(node)? {
            self.paint_top(canvas, Some(node), child, self.below(node, at), cut)?;
        }
        Ok(())
    }

    /// Where the children of a box are placed from: its own place, less how far it is scrolled.
    fn below(&self, node: NodeId, at: sk::Point) -> sk::Point {
        match self.taffy.get_node_context(node) {
            Some(item) if item.scroll != 0.0 => sk::Point::new(at.x, at.y - item.scroll),
            _ => at,
        }
    }

    /// What is under a point of the window.
    pub fn hit(&self, point: sk::Point) -> Hit {
        let mut hit = Hit::default();
        // The top layer first, as it is painted over everything.
        let mut tops = Vec::new();
        self.tops(None, self.root, sk::Point::default(), &mut tops);
        for (parent, node, origin) in tops.into_iter().rev() {
            if self.hit_in(parent, node, origin, point, &mut hit, true) {
                return hit;
            }
            if self.covers(parent, node, origin, point) {
                hit.over_top = true;
            }
        }
        self.hit_in(None, self.root, sk::Point::default(), point, &mut hit, false);
        hit
    }

    /// Whether a box that takes the pointer is over a point, control or not.
    fn covers(
        &self,
        parent: Option<NodeId>,
        node: NodeId,
        origin: sk::Point,
        point: sk::Point,
    ) -> bool {
        let Ok(layout) = self.taffy.layout(node) else { return false };
        let at = origin + place(&self.taffy, parent, layout);
        let rect = sk::Rect::from_xywh(at.x, at.y, layout.size.width, layout.size.height);
        let shown = self.taffy.get_node_context(node).is_some_and(|item| !item.inert);
        shown && inside(rect, point)
    }

    /// The boxes of the top layer, with their parents and the origin they are placed from.
    fn tops(
        &self,
        parent: Option<NodeId>,
        node: NodeId,
        origin: sk::Point,
        out: &mut Vec<(Option<NodeId>, NodeId, sk::Point)>,
    ) {
        let Ok(layout) = self.taffy.layout(node) else { return };
        if let Some(item) = self.taffy.get_node_context(node) {
            if item.top {
                out.push((parent, node, origin));
                return;
            }
            if item.inert {
                return;
            }
        }
        let at = origin + place(&self.taffy, parent, layout);
        for child in self.taffy.children(node).unwrap_or_default() {
            self.tops(Some(node), child, self.below(node, at), out);
        }
    }

    fn hit_in(
        &self,
        parent: Option<NodeId>,
        node: NodeId,
        origin: sk::Point,
        point: sk::Point,
        hit: &mut Hit,
        top: bool,
    ) -> bool {
        let Ok(layout) = self.taffy.layout(node) else { return false };
        let at = origin + place(&self.taffy, parent, layout);
        let rect = sk::Rect::from_xywh(at.x, at.y, layout.size.width, layout.size.height);
        let item = self.taffy.get_node_context(node);
        if item.is_some_and(|item| item.inert || (item.top && !top)) {
            return false;
        }
        // Children last painted are on top: they are asked first. A child may stand outside
        // its parent's box, so they are asked whatever the point.
        let children = self.taffy.children(node).unwrap_or_default();
        // A scrolling region's children are cut at its edge: nothing outside it is under the
        // pointer, and what is in it is moved by the scroll.
        let cut = item.is_some_and(|item| item.clip) && !inside(rect, point);
        let inner = self.below(node, at);
        for child in children.into_iter().rev().filter(|_| !cut) {
            if self.hit_in(Some(node), child, inner, point, hit, false) {
                if hit.key.is_none()
                    && let Some(key) = item.and_then(|item| item.key)
                    && inside(rect, point)
                {
                    hit.key = Some(key);
                }
                return true;
            }
        }
        if !inside(rect, point) {
            return false;
        }
        let Some(item) = item else { return false };
        if (item.key.is_none() || item.disabled) && !item.drag {
            return false;
        }
        if item.disabled {
            hit.drag = item.drag;
            return true;
        }
        hit.key = item.key;
        hit.drag = item.drag;
        true
    }

    /// The title of what is under a point (`title=`): that of the innermost box there, or
    /// of the nearest box around it that has one. A box that takes no pointer, and what is cut
    /// off by a scrolling region's edge, is not there.
    pub fn title_at(&self, point: sk::Point) -> Option<String> {
        let mut tops = Vec::new();
        self.tops(None, self.root, sk::Point::default(), &mut tops);
        for (parent, node, origin) in tops.into_iter().rev() {
            if let Some(found) = self.title_in(parent, node, origin, point, None, true) {
                return found;
            }
        }
        self.title_in(None, self.root, sk::Point::default(), point, None, false).flatten()
    }

    /// `Some` when the point is in the box or in what is in it: the title that is then the
    /// nearest, if any.
    fn title_in(
        &self,
        parent: Option<NodeId>,
        node: NodeId,
        origin: sk::Point,
        point: sk::Point,
        inherited: Option<&str>,
        top: bool,
    ) -> Option<Option<String>> {
        let layout = self.taffy.layout(node).ok()?;
        let at = origin + place(&self.taffy, parent, layout);
        let rect = sk::Rect::from_xywh(at.x, at.y, layout.size.width, layout.size.height);
        let item = self.taffy.get_node_context(node);
        if item.is_some_and(|item| item.inert || (item.top && !top)) {
            return None;
        }
        let own = item.and_then(|item| item.title.as_deref()).or(inherited);
        let cut = item.is_some_and(|item| item.clip) && !inside(rect, point);
        let inner = self.below(node, at);
        if !cut {
            for child in self.taffy.children(node).unwrap_or_default().into_iter().rev() {
                if let Some(found) = self.title_in(Some(node), child, inner, point, own, false) {
                    return Some(found);
                }
            }
        }
        inside(rect, point).then(|| own.map(str::to_owned))
    }

    /// The scrolling regions that have a name, outer ones before the ones in them, each with
    /// how far it can be scrolled.
    pub fn regions(&self) -> Vec<Region> {
        let mut out = Vec::new();
        self.regions_in(None, self.root, sk::Point::default(), &mut out);
        out
    }

    fn regions_in(
        &self,
        parent: Option<NodeId>,
        node: NodeId,
        origin: sk::Point,
        out: &mut Vec<Region>,
    ) {
        let Ok(layout) = self.taffy.layout(node) else { return };
        let at = origin + place(&self.taffy, parent, layout);
        let item = self.taffy.get_node_context(node);
        if item.is_some_and(|item| item.inert) {
            return;
        }
        if let Some(item) = item
            && item.region
            && !item.name.is_empty()
        {
            let max = (self.content_height(node).unwrap_or(0.0) - layout.size.height).max(0.0);
            out.push(Region {
                key: crate::anim::key(item.name),
                rect: sk::Rect::from_xywh(at.x, at.y, layout.size.width, layout.size.height),
                max,
            });
        }
        for child in self.taffy.children(node).unwrap_or_default() {
            self.regions_in(Some(node), child, self.below(node, at), out);
        }
    }

    /// Puts every named scrolling region where the window keeps it: `place` is given the
    /// region's key and how far it can be scrolled, and answers the offset to use.
    pub fn scroll_to(&mut self, mut place: impl FnMut(Key, f32) -> f32) {
        let mut found = Vec::new();
        self.regions_of(self.root, &mut found);
        for (node, key, max) in found {
            let offset = place(key, max);
            if let Some(item) = self.taffy.get_node_context_mut(node) {
                item.scroll = offset;
            }
        }
    }

    fn regions_of(&self, node: NodeId, out: &mut Vec<(NodeId, Key, f32)>) {
        if let Some(item) = self.taffy.get_node_context(node)
            && item.region
            && !item.name.is_empty()
            && let Ok(layout) = self.taffy.layout(node)
        {
            let max = (self.content_height(node).unwrap_or(0.0) - layout.size.height).max(0.0);
            out.push((node, crate::anim::key(item.name), max));
        }
        for child in self.taffy.children(node).unwrap_or_default() {
            self.regions_of(child, out);
        }
    }

    /// The boxes that are controls, with where they are: what a screen reader and the
    /// keyboard's focus are given.
    pub fn controls(&self) -> Vec<Control> {
        let mut out = Vec::new();
        self.controls_in(None, self.root, sk::Point::default(), None, false, &mut out);
        // A modal dialog that is up leaves the screen beneath it out of reach.
        if out.iter().any(|control| control.modal) {
            out.retain(|control| control.modal);
        }
        out
    }

    fn controls_in(
        &self,
        parent: Option<NodeId>,
        node: NodeId,
        origin: sk::Point,
        region: Option<Key>,
        modal: bool,
        out: &mut Vec<Control>,
    ) {
        let Ok(layout) = self.taffy.layout(node) else { return };
        let at = origin + place(&self.taffy, parent, layout);
        let item = self.taffy.get_node_context(node);
        if item.is_some_and(|item| item.inert) {
            return;
        }
        let modal = modal || item.is_some_and(|item| item.modal);
        if let Some(item) = item
            && let Some(key) = item.key
        {
            out.push(Control {
                key,
                name: item.name,
                rect: sk::Rect::from_xywh(at.x, at.y, layout.size.width, layout.size.height),
                access: item.access.clone(),
                editable: item.editable,
                value: item.value.clone(),
                disabled: item.disabled,
                slider: item.slider,
                carry: item.carry,
                tab: item.tab,
                untab: item.untab,
                carry_in: item.carry_in,
                double: item.double,
                walks: item.walks,
                busy: item.busy,
                modal,
                speech: item.speech.clone(),
                region,
            });
        }
        // What is in a scrolling region lies in it, and the region is the innermost there is.
        let region = match item {
            Some(item) if item.region && !item.name.is_empty() => Some(crate::anim::key(item.name)),
            _ => region,
        };
        for child in self.taffy.children(node).unwrap_or_default() {
            self.controls_in(Some(node), child, self.below(node, at), region, modal, out);
        }
    }

    /// The boxes a screen reader is told of that are not controls: ones with words and no key
    /// (a hidden line, a live region, a label). Each has a key made for it that stands for it
    /// in the accessibility tree only; it is not a stop of the keyboard. Said while a screen
    /// reader is running, so it is not asked for otherwise.
    pub fn notes(&self) -> Vec<Control> {
        let mut out = Vec::new();
        self.notes_in(None, self.root, sk::Point::default(), &mut out);
        out
    }

    fn notes_in(
        &self,
        parent: Option<NodeId>,
        node: NodeId,
        origin: sk::Point,
        out: &mut Vec<Control>,
    ) {
        let Ok(layout) = self.taffy.layout(node) else { return };
        let at = origin + place(&self.taffy, parent, layout);
        let item = self.taffy.get_node_context(node);
        if let Some(item) = item
            && item.key.is_none()
            && (item.access.is_some() || item.speech.live.is_some())
        {
            out.push(Control {
                key: crate::anim::sub(crate::anim::key("note"), out.len() as u64),
                name: item.name,
                rect: sk::Rect::from_xywh(at.x, at.y, layout.size.width, layout.size.height),
                access: item.access.clone(),
                editable: false,
                value: None,
                disabled: item.disabled,
                slider: false,
                carry: false,
                tab: false,
                untab: false,
                carry_in: None,
                double: false,
                walks: false,
                busy: item.busy,
                modal: false,
                speech: item.speech.clone(),
                region: None,
            });
        }
        for child in self.taffy.children(node).unwrap_or_default() {
            self.notes_in(Some(node), child, self.below(node, at), out);
        }
    }

    /// Where the first box of this name is, in the window.
    pub fn find(&self, name: &str) -> Option<sk::Rect> {
        self.find_in(None, self.root, sk::Point::default(), name)
    }

    fn find_in(
        &self,
        parent: Option<NodeId>,
        node: NodeId,
        origin: sk::Point,
        name: &str,
    ) -> Option<sk::Rect> {
        let layout = self.taffy.layout(node).ok()?;
        let at = origin + place(&self.taffy, parent, layout);
        if self.taffy.get_node_context(node).is_some_and(|item| item.name == name) {
            return Some(sk::Rect::from_xywh(at.x, at.y, layout.size.width, layout.size.height));
        }
        self.taffy
            .children(node)
            .ok()?
            .into_iter()
            .find_map(|child| self.find_in(Some(node), child, self.below(node, at), name))
    }

    /// Paints a box and what is in it. A box of the top layer is left for later unless
    /// `top` says this is its turn.
    fn paint_node(
        &self,
        canvas: &sk::Canvas,
        parent: Option<NodeId>,
        node: NodeId,
        origin: sk::Point,
        top: bool,
    ) -> Result<(), Error> {
        let layout = self.taffy.layout(node)?;
        let mut at = origin + place(&self.taffy, parent, layout);
        let Some(item) = self.taffy.get_node_context(node) else {
            for child in self.taffy.children(node)? {
                self.paint_node(canvas, Some(node), child, at, false)?;
            }
            return Ok(());
        };
        if item.look.whole {
            at = sk::Point::new(at.x.round(), at.y.round());
        }
        let rect = sk::Rect::from_xywh(at.x, at.y, layout.size.width, layout.size.height);
        if item.top && !top {
            return Ok(());
        }
        let look = &item.look;
        if look.opacity <= 0.0 {
            return Ok(());
        }
        // A layer that is opaque all through takes ClearType's text. Its inside is painted
        // with the same call, on a canvas that already knows its pixel order.
        if look.lcd
            && canvas.props().is_none_or(|p| p.pixel_geometry() == sk::PixelGeometry::Unknown)
        {
            let mut result = Ok(());
            if crate::layer::lcd(canvas, rect, self.samples, |inner| {
                result = self.paint_node(inner, parent, node, origin, top);
            }) {
                return result;
            }
            // No layer available. Paint directly without re-entering the LCD path.
        }
        if look.layer {
            let mut result = Ok(());
            // The shadow of a box reaches past it: the layer is made wide enough for it.
            // The box may be drawn away from its place (`look.shift`), the layer with it.
            let (dx, dy) = look.shift;
            let reach = sk::Rect::new(
                rect.left + dx - 80.0,
                rect.top + dy - 80.0,
                rect.right + dx + 80.0,
                rect.bottom + dy + 80.0,
            );
            // What lies behind the box is blurred on the canvas it lies on: in the box's own
            // layer there is nothing behind it to blur.
            if look.backdrop > 0.0 {
                canvas.save();
                if look.shift != (0.0, 0.0) {
                    canvas.translate(look.shift);
                }
                paint_backdrop(canvas, look, snap_rect(rect));
                canvas.restore();
            }
            crate::layer::coverage(canvas, reach, |inner| {
                result = self.paint_inside(inner, node, layout, rect, at, item, false);
            });
            return result;
        }
        self.paint_inside(canvas, node, layout, rect, at, item, true)
    }

    /// A box and what is in it, once it is known which canvas it goes on.
    #[allow(clippy::too_many_arguments)]
    fn paint_inside(
        &self,
        canvas: &sk::Canvas,
        node: NodeId,
        layout: &taffy::Layout,
        rect: sk::Rect,
        at: sk::Point,
        item: &Item,
        backdrop: bool,
    ) -> Result<(), Error> {
        let look = &item.look;
        let layered = look.opacity < 1.0;
        let saved = canvas.save();
        if look.snap {
            canvas.translate((rect.left.round() - rect.left, rect.top.round() - rect.top));
        }
        // The scale is the box's own transform: the layer that blurs and fades it is laid
        // under it, so the blur is of the scaled picture, as `filter` is on a `transform`.
        if look.shift != (0.0, 0.0) {
            canvas.translate(look.shift);
        }
        if look.scale != 1.0 {
            let about = sk::Point::new(
                rect.left + rect.width() * look.pivot.0,
                rect.top + rect.height() * look.pivot.1,
            );
            canvas.translate(about);
            canvas.scale((look.scale, look.scale));
            canvas.translate(-about);
        }
        // The box itself is on whole pixels as the browser paints it; what is in it moves with
        // the layer's whole-pixel origin (`snap`), so the box is put back by what the layer moved.
        let mut boxed = snap_rect(rect);
        if look.snap {
            boxed.offset((rect.left - rect.left.round(), rect.top - rect.top.round()));
        }
        // An opacity layer starts transparent. Sample the parent before
        // opening it, fading the filtered pixels along with the panel.
        let separate = backdrop && look.backdrop > 0.0 && (layered || look.blur > 0.0);
        if separate {
            paint_backdrop(canvas, look, boxed);
        }
        if look.blur > 0.0 {
            let mut paint = sk::Paint::default();
            paint.set_alpha_f(look.opacity);
            paint.set_image_filter(sk::image_filters::blur(
                (look.blur, look.blur),
                sk::TileMode::Decal,
                None,
                None,
            ));
            canvas.save_layer(&sk::canvas::SaveLayerRec::default().paint(&paint));
        } else if layered {
            canvas.save_layer_alpha_f(None, look.opacity);
        }
        paint_box(canvas, look, boxed, backdrop && !separate);
        match &item.content {
            Content::Nothing => {}
            Content::Text { shaped, colour } => {
                let baseline = shaped.baseline(rect.top, rect.height()).round();
                shaped.draw(canvas, rect.left, baseline, *colour);
            }
            // The browser paints an inline SVG from a whole pixel.
            Content::Icon { icon, colour } => icon.draw(
                canvas,
                sk::Point::new(rect.left.round(), rect.top.round()),
                rect.width(),
                *colour,
            ),
            Content::Draw(draw) => draw(canvas, rect),
            Content::Ellipsis { shaped, colour, cut, .. } => {
                let baseline = shaped.baseline(rect.top, rect.height()).round();
                match &*cut.borrow() {
                    Some((head, tail)) => {
                        head.draw(canvas, rect.left, baseline, *colour);
                        tail.draw(canvas, rect.left + head.width, baseline, *colour);
                    }
                    None => shaped.draw(canvas, rect.left, baseline, *colour),
                }
            }
            Content::Paragraph { style, colour, align, lines, tail, .. } => {
                if let (Some(tail), Some(last)) = (&*tail.borrow(), lines.borrow().last()) {
                    // The ellipsis follows the advance of the last line.
                    let index = lines.borrow().len() - 1;
                    let top = rect.top + style.line * index as f32;
                    let x = match align {
                        Align::Start => rect.left,
                        Align::Center => {
                            rect.left
                                + (rect.width() - ((last.width + tail.width) * 64.0).ceil() / 64.0)
                                    / 2.0
                        }
                        Align::End => rect.right - ((last.width + tail.width) * 64.0).ceil() / 64.0,
                    };
                    tail.draw(
                        canvas,
                        x + last.width,
                        last.baseline(top, style.line).round(),
                        *colour,
                    );
                }
                for (index, line) in lines.borrow().iter().enumerate() {
                    let top = rect.top + style.line * index as f32;
                    let extra = match (&*tail.borrow(), index + 1 == lines.borrow().len()) {
                        (Some(tail), true) => tail.width,
                        _ => 0.0,
                    };
                    let x = match align {
                        Align::Start => rect.left,
                        Align::Center => {
                            rect.left
                                + (rect.width() - ((line.width + extra) * 64.0).ceil() / 64.0) / 2.0
                        }
                        Align::End => rect.right - ((line.width + extra) * 64.0).ceil() / 64.0,
                    };
                    line.draw(canvas, x, line.baseline(top, style.line).round(), *colour);
                }
            }
        }
        let unclipped = canvas.save();
        if item.clip {
            canvas.clip_rect(snap_rect(rect), None, true);
        }
        let inner = self.below(node, at);
        // At more than 100 percent the browser keeps a list that scrolls in a layer of its
        // own, and draws its text in gray: measured on 2.5.6's sync panel at 150 percent.
        let own_layer = item.scrollbar.is_some()
            && item.clip
            && self.content_height(node)? > rect.height() + 0.01
            && canvas.local_to_device_as_3x3().scale_x() > 1.01;
        if own_layer {
            let mut result = Ok(());
            crate::layer::coverage(canvas, snap_rect(rect), |inner_canvas| {
                for child in self.taffy.children(node).unwrap_or_default() {
                    if result.is_ok() {
                        result = self.paint_node(inner_canvas, Some(node), child, inner, false);
                    }
                }
            });
            result?;
        } else {
            for child in self.taffy.children(node)? {
                self.paint_node(canvas, Some(node), child, inner, false)?;
            }
        }
        if let (true, Some(colour)) = (item.clip, item.scrollbar) {
            // The bar is over the list, outside the cut.
            canvas.restore_to_count(unclipped);
            crate::scrollbar::paint(
                canvas,
                snap_rect(rect),
                self.content_height(node)?,
                item.scroll,
                colour,
            );
        }
        if item.bar {
            // How far the content reaches: the lowest bottom edge among the children.
            let mut content = 0.0_f32;
            for child in self.taffy.children(node)? {
                let at = self.taffy.layout(child)?;
                content = content.max(at.location.y + at.size.height);
            }
            if content > layout.size.height {
                paint_scrollbar(canvas, rect, item.scroll, content);
            }
        }
        canvas.restore_to_count(saved);
        Ok(())
    }
}

/// The scroll bar Chromium draws on Windows for a region that scrolls: a track at the right
/// edge, a button 15 pixels tall at each end with a small triangle in it, and a thumb as long
/// as the part of the content in view, rounded at both ends. Measured off the pictures of
/// 2.5.6 at 100 and 150 percent: the track is as wide as 15 pixels come to on whole device
/// pixels (15 at 100 percent, 23 at 150), and the parts in it keep their places in pixels
/// of the page.
fn paint_scrollbar(canvas: &sk::Canvas, rect: sk::Rect, scroll: f32, content: f32) {
    let s = canvas.local_to_device_as_3x3().scale_x();
    let dev = |v: f32| (v * s).round();
    let css = |v: f32| v / s;
    let gray = |v: f32| sk::Color4f::new(v / 255.0, v / 255.0, v / 255.0, 1.0);
    let right = css(dev(rect.right));
    let left = css(dev(rect.right) - (15.0 * s).round());
    let (top, bottom) = (css(dev(rect.top)), css(dev(rect.bottom)));
    let mut track = sk::Paint::new(gray(252.0), None);
    track.set_anti_alias(false);
    canvas.draw_rect(sk::Rect::new(left, top, right, bottom), &track);
    let mut ink = sk::Paint::new(gray(139.0), None);
    ink.set_anti_alias(true);
    // A triangle with its two lower corners cut, as the browser draws it: the point 4 pixels
    // down in a button of 15, the widest place at 10.4 and the base at 12.
    let corners = [(0.0, 4.0), (4.5, 10.4), (4.0, 12.0), (-4.0, 12.0), (-4.5, 10.4)];
    let cx = right - 7.5;
    for (at, up) in [(top, true), (bottom - 15.0, false)] {
        let mut path = sk::PathBuilder::new();
        for (index, (dx, dy)) in corners.iter().enumerate() {
            let dy = if up { *dy } else { 16.0 - dy };
            let point = (cx + dx, at + dy);
            if index == 0 {
                path.move_to(point);
            } else {
                path.line_to(point);
            }
        }
        path.close();
        canvas.draw_path(&path.detach(), &ink);
    }
    let run = (bottom - top) - 30.0;
    let view = rect.height();
    let length = (run * view / content).round().max(15.0);
    let range = (content - view).max(1.0);
    let from = top + 15.0 + ((run - length) * (scroll / range).clamp(0.0, 1.0)).round();
    let thumb = sk::Rect::new(cx - 4.5, from + 3.0, cx + 4.5, from + length - 1.0);
    canvas.draw_round_rect(thumb, 4.5, 4.5, &ink);
}

/// How large a box's own content makes it: only paragraphs have a size of their own.
fn measure(
    fonts: &Fonts,
    known: Size<Option<f32>>,
    available: Size<AvailableSpace>,
    item: Option<&mut Item>,
) -> Size<f32> {
    if let Some(Item { content: Content::Ellipsis { text, style, shaped, cut, .. }, .. }) = item {
        let natural = (shaped.width * 64.0).ceil() / 64.0;
        // A width given for the box, or one it is offered, cuts the line; a question about how
        // wide the line would like to be leaves what was cut as it was.
        let offered = known.width.or(match available.width {
            AvailableSpace::Definite(width) => Some(width),
            _ => None,
        });
        if let Some(offered) = offered {
            *cut.borrow_mut() = fonts.fit(text, style, offered);
        }
        let width = known.width.unwrap_or_else(|| offered.map_or(natural, |w| w.min(natural)));
        return Size { width, height: known.height.unwrap_or(style.line) };
    }
    let Some(Item {
        content: Content::Paragraph { text, style, lines, max_lines, tail, .. }, ..
    }) = item
    else {
        return Size { width: known.width.unwrap_or(0.0), height: known.height.unwrap_or(0.0) };
    };
    let limit = known.width.unwrap_or(match available.width {
        AvailableSpace::Definite(width) => width,
        AvailableSpace::MinContent => 0.0,
        AvailableSpace::MaxContent => f32::INFINITY,
    });
    let (wrapped, cut) = match max_lines {
        Some(max) => fonts.clamp(text, style, limit, *max),
        None => (fonts.wrap(text, style, limit), None),
    };
    *tail.borrow_mut() = cut;
    let widest = wrapped.iter().map(|line| (line.width * 64.0).ceil() / 64.0).fold(0.0, f32::max);
    let size = Size {
        width: known.width.unwrap_or(widest),
        height: known.height.unwrap_or(style.line * wrapped.len() as f32),
    };
    *lines.borrow_mut() = wrapped;
    size
}

fn add(taffy: &mut TaffyTree<Item>, node: Node) -> Result<NodeId, Error> {
    let children =
        node.children.into_iter().map(|child| add(taffy, child)).collect::<Result<Vec<_>, _>>()?;
    let id = taffy.new_with_children(node.style, &children)?;
    taffy.set_node_context(id, Some(node.item))?;
    Ok(id)
}

/// A place in a parent as the browser keeps it, in 64ths of a pixel. Where the parent centers
/// its children the browser works it out as half the room less half the child, each half
/// rounded up, so a place that falls on half a 64th goes down; anywhere else (the gaps of
/// `space-between`) it goes up. Both were read off the home screen of 2.5.6: "Create a Pod"
/// at 501.59375 and "Friends" at 570.46875.
fn snap_place(value: f32, centered: bool) -> f32 {
    let raw = value * 64.0;
    let whole = if centered { (raw - 0.5).ceil() } else { (raw + 0.5).floor() };
    whole / 64.0
}

/// Where a child is in its parent, snapped as the browser keeps it.
fn place(taffy: &TaffyTree<Item>, parent: Option<NodeId>, layout: &Layout) -> sk::Point {
    let (mut across, mut down) = (false, false);
    if let Some(style) = parent.and_then(|parent| taffy.style(parent).ok()) {
        let row =
            !matches!(style.flex_direction, FlexDirection::Column | FlexDirection::ColumnReverse);
        let main = style.justify_content == JustifyContent::CENTER;
        let cross = style.align_items == AlignItems::CENTER;
        let grid = style.display == Display::Grid;
        let items = style.justify_items == AlignItems::CENTER;
        (across, down) = if grid {
            (items, cross)
        } else if row {
            (main, cross)
        } else {
            (cross, main)
        };
    }
    sk::Point::new(snap_place(layout.location.x, across), snap_place(layout.location.y, down))
}

/// Whether a point is in a box, its right and bottom edges left out.
fn inside(rect: sk::Rect, point: sk::Point) -> bool {
    point.x >= rect.left && point.x < rect.right && point.y >= rect.top && point.y < rect.bottom
}

/// A box's edges as the browser paints them: on whole pixels.
fn snap_rect(rect: sk::Rect) -> sk::Rect {
    let (left, top) = (rect.left.round(), rect.top.round());
    sk::Rect::new(left, top, rect.right.round(), rect.bottom.round())
}

/// A box's shadow, ground and border.
/// The fill of a box with plain round corners (a circle, a pill, `border-radius`), smoothed by
/// coverage and not by samples. The browser draws a rounded rectangle with its own operation,
/// whose edge is the exact share of each pixel the shape covers (scripts/ab/compare.py on the
/// play button: edge pixels of 0.957 and 0.574 where four samples give quarters); only a path
/// (Orca's corner, an icon) is smoothed by the page's four samples. A rectangle drawn without
/// smoothing carries the coverage in its shader, so no layer is needed. False when the fill is
/// not one colour, which is drawn as a path.
fn round_ground(canvas: &sk::Canvas, rect: sk::Rect, radius: f32, paint: &sk::Paint) -> bool {
    use std::cell::RefCell;
    thread_local! {
        static EFFECT: RefCell<Option<sk::RuntimeEffect>> = const { RefCell::new(None) };
    }
    const SKSL: &str = r#"
        uniform float4 uBox;
        uniform float uRadius;
        uniform float uPixel;
        uniform half4 uColour;
        half4 main(float2 p) {
            float2 half_ = (uBox.zw - uBox.xy) * 0.5;
            float2 q = abs(p - (uBox.xy + uBox.zw) * 0.5) - (half_ - uRadius);
            float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - uRadius;
            float a = clamp(0.5 - d * uPixel, 0.0, 1.0);
            return uColour * a;
        }
    "#;
    if paint.shader().is_some()
        || paint.blend_mode_or(sk::BlendMode::SrcOver) != sk::BlendMode::SrcOver
    {
        return false;
    }
    let effect = EFFECT.with(|cell| {
        let mut cell = cell.borrow_mut();
        if cell.is_none() {
            *cell = sk::RuntimeEffect::make_for_shader(SKSL, None).ok();
        }
        cell.clone()
    });
    let Some(effect) = effect else { return false };
    let radius = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let colour = paint.color4f();
    let matrix = canvas.local_to_device_as_3x3();
    let pixel = matrix.scale_x().abs().max(f32::EPSILON);
    let mut builder = sk::runtime_effect::RuntimeShaderBuilder::new(effect);
    let _ = builder.set_uniform_float("uBox", &[rect.left, rect.top, rect.right, rect.bottom]);
    let _ = builder.set_uniform_float("uRadius", &[radius]);
    let _ = builder.set_uniform_float("uPixel", &[pixel]);
    let _ = builder.set_uniform_float(
        "uColour",
        &[colour.r * colour.a, colour.g * colour.a, colour.b * colour.a, colour.a],
    );
    let mut fill = sk::Paint::default();
    fill.set_shader(builder.make_shader(&sk::Matrix::new_identity()));
    fill.set_anti_alias(false);
    let grown = rect.with_outset((1.0 / pixel, 1.0 / pixel));
    canvas.draw_rect(grown, &fill);
    true
}

/// What lies behind a box blurred, within the box's corners (`backdrop-filter: blur()`).
fn paint_backdrop(canvas: &sk::Canvas, look: &Look, rect: sk::Rect) {
    let (outer, k) = look.corners.rounded(rect);
    canvas.save();
    canvas.clip_path(&outer.path(k), sk::ClipOp::Intersect, true);
    let blur = look.backdrop;
    if let Some(filter) =
        sk::image_filters::blur((blur, blur), sk::TileMode::Mirror, None, Some(rect.into()))
    {
        let mut paint = sk::Paint::default();
        paint.set_alpha_f(look.opacity);
        canvas.save_layer(&sk::canvas::SaveLayerRec::default().backdrop(&filter).paint(&paint));
        canvas.restore();
    }
    canvas.restore();
}

fn paint_box(canvas: &sk::Canvas, look: &Look, rect: sk::Rect, backdrop: bool) {
    if look.ground.is_none()
        && look.backdrop <= 0.0
        && look.border.is_none()
        && look.shadow.is_none()
        && look.outline.is_none()
    {
        return;
    }
    let (outer, k) = look.corners.rounded(rect);
    let outline = outer.path(k);
    if let Some(shadow) = look.shadow {
        let mut paint = sk::Paint::new(shadow.colour, None);
        paint.set_anti_alias(true);
        // The browser blurs a shadow with a sigma of half its blur radius.
        if shadow.blur > 0.0 {
            paint.set_mask_filter(sk::MaskFilter::blur(
                sk::BlurStyle::Normal,
                shadow.blur / 2.0,
                false,
            ));
        }
        canvas.save();
        canvas.clip_path(&outline, sk::ClipOp::Difference, true);
        canvas.translate((shadow.x, shadow.y));
        canvas.draw_path(&outline, &paint);
        canvas.restore();
    }
    if backdrop && look.backdrop > 0.0 {
        paint_backdrop(canvas, look, rect);
    }
    if let Some(ground) = &look.ground {
        let mut paint = ground.clone();
        paint.set_anti_alias(true);
        let round = match look.corners {
            Corners::Round(r) => round_ground(canvas, rect, r, &paint),
            Corners::Orca(_) => false,
        };
        if !round {
            canvas.draw_path(&outline, &paint);
        }
    }
    if let Some((width, colour)) = look.border
        && width > 0.0
        && colour.a > 0.0
    {
        let inner = outer.inset(width);
        let mut ring = sk::PathBuilder::new();
        ring.add_path(&outline, None);
        ring.add_path(&outer.inner_path(&inner, k), None);
        ring.set_fill_type(sk::PathFillType::EvenOdd);
        let ring = ring.detach();
        let mut paint = sk::Paint::new(colour, None);
        paint.set_anti_alias(true);
        canvas.draw_path(&ring, &paint);
    }
    if let Some((width, offset, colour)) = look.outline {
        // The outline's band runs from `offset` out to `offset + width`, its corners grown by
        // as much, as the browser draws an outline round a rounded box.
        let grow = offset + width;
        let band =
            sk::Rect::new(rect.left - grow, rect.top - grow, rect.right + grow, rect.bottom + grow);
        let corners = match look.corners {
            Corners::Round(r) => Corners::Round(if r > 0.0 { r + grow } else { 0.0 }),
            Corners::Orca(radii) => {
                Corners::Orca(radii.map(|r| if r > 0.0 { r + grow / CORNER_SCALE } else { 0.0 }))
            }
        };
        let (outer, k) = corners.rounded(band);
        let inner = outer.inset(width);
        let mut ring = sk::PathBuilder::new();
        ring.add_path(&outer.path(k), None);
        ring.add_path(&outer.inner_path(&inner, k), None);
        ring.set_fill_type(sk::PathFillType::EvenOdd);
        let mut paint = sk::Paint::new(colour, None);
        paint.set_anti_alias(true);
        canvas.draw_path(&ring.detach(), &paint);
    }
}

/// A colour from its 8-bit channels and an alpha from 0 to 1, as CSS writes `rgb(r g b / a)`.
pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> sk::Color4f {
    sk::Color4f::new(f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0, a)
}

/// An opaque colour from `#rrggbb` as a number.
pub fn hex(rgb: u32) -> sk::Color4f {
    rgba((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 1.0)
}

/// A paint of one colour.
pub fn solid(colour: sk::Color4f) -> sk::Paint {
    sk::Paint::new(colour, None)
}

#[cfg(test)]
mod round_tests {
    use super::*;

    #[test]
    fn guest_menu_backdrop_fades_with_the_menu() {
        let fonts = Fonts::new().expect("shipped fonts");
        let sample = |opacity| {
            let mut surface = sk::surfaces::raster_n32_premul((40, 40)).expect("test surface");
            let canvas = surface.canvas();
            canvas.clear(sk::Color::BLACK);
            canvas.draw_rect(
                sk::Rect::new(20.0, 0.0, 40.0, 40.0),
                &sk::Paint::new(sk::Color4f::new(1.0, 1.0, 1.0, 1.0), None),
            );
            let node = Node::new(Style {
                size: Size {
                    width: taffy::prelude::length(40.0),
                    height: taffy::prelude::length(40.0),
                },
                ..Style::default()
            })
            .look(Look {
                backdrop: 4.0,
                opacity,
                scale: 0.96 + 0.04 * opacity,
                ..Look::default()
            });
            let mut tree = Tree::new(node).expect("menu tree");
            tree.layout(&fonts, 40.0, 40.0).expect("menu layout");
            tree.paint(canvas).expect("menu paint");
            let mut bytes = [0u8; 4];
            assert!(surface.read_pixels(
                &sk::ImageInfo::new_n32_premul((1, 1), None),
                &mut bytes,
                4,
                (19, 20)
            ));
            bytes[0]
        };
        let levels = [0.0, 0.25, 0.5, 0.75, 1.0].map(sample);
        assert!(levels.windows(2).all(|pair| pair[0] < pair[1]), "{levels:?}");
    }

    #[test]
    fn a_round_fill_is_solid_inside_clear_outside_and_smoothed_by_coverage_at_the_edge() {
        let Some(mut surface) = sk::surfaces::raster_n32_premul((40, 40)) else { return };
        let paint = sk::Paint::new(sk::Color4f::new(1.0, 1.0, 1.0, 1.0), None);
        assert!(round_ground(surface.canvas(), sk::Rect::new(4.0, 4.0, 36.0, 36.0), 16.0, &paint));
        let info = sk::ImageInfo::new_n32_premul((40, 40), None);
        let mut bytes = vec![0u8; 40 * 40 * 4];
        assert!(surface.read_pixels(&info, &mut bytes, 160, (0, 0)));
        let alpha = |x: usize, y: usize| bytes[(y * 40 + x) * 4 + 3];
        assert_eq!(alpha(20, 20), 255);
        assert_eq!(alpha(1, 1), 0);
        // Along the rim the shares are not the quarters that four samples give.
        let odd = (4..36)
            .map(|x| alpha(x, 5))
            .chain((4..36).map(|y| alpha(5, y)))
            .any(|a| a > 8 && a < 247 && [64u8, 128, 192].iter().all(|q| a.abs_diff(*q) > 6));
        assert!(odd);
    }
}
