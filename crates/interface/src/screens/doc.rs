// <wtl> project: orca | file: crates/interface/src/screens/doc.rs | author: watchthelight </wtl>
//! A document that came with Orca, the privacy policy or the terms (ui/Doc.svelte, lib/doc.ts):
//! headings, paragraphs and lists, with **strong** and `code` inside them. The reader of the
//! small part of Markdown the policies use is `parse`; `article` draws what it read.

use orca_ui::sk;
use orca_ui::text::{Face, Shaped, Style as TextStyle};
use orca_ui::tree::Node;
use orca_ui::tree::taffy::prelude::*;

use crate::controls::Ui;
use crate::theme::{space, text};

/// A run of text inside a block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub strong: bool,
    pub code: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    H1(Vec<Run>),
    H2(Vec<Run>),
    P(Vec<Run>),
    List(Vec<Vec<Run>>),
}

/// Splits a line of text into runs at `**` and backticks.
pub fn runs(line: &str) -> Vec<Run> {
    let mut out = Vec::new();
    let (mut strong, mut code) = (false, false);
    let mut current = String::new();
    let push = |out: &mut Vec<Run>, current: &mut String, strong: bool, code: bool| {
        if !current.is_empty() {
            out.push(Run { text: std::mem::take(current), strong, code });
        }
    };
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if !code && c == '*' && chars.peek() == Some(&'*') {
            chars.next();
            push(&mut out, &mut current, strong, code);
            strong = !strong;
        } else if c == '`' {
            push(&mut out, &mut current, strong, code);
            code = !code;
        } else {
            current.push(c);
        }
    }
    push(&mut out, &mut current, strong, code);
    out
}

/// The blocks of a document. HTML comments (the file header) are left out.
pub fn parse(source: &str) -> Vec<Block> {
    let mut clean = String::new();
    let mut rest = source;
    while let Some(start) = rest.find("<!--") {
        clean.push_str(&rest[..start]);
        match rest[start..].find("-->") {
            Some(end) => rest = &rest[start + end + 3..],
            None => {
                rest = "";
                break;
            }
        }
    }
    clean.push_str(rest);
    let mut blocks = Vec::new();
    let mut paragraph: Vec<String> = Vec::new();
    let mut items: Option<Vec<String>> = None;
    let flush =
        |blocks: &mut Vec<Block>, paragraph: &mut Vec<String>, items: &mut Option<Vec<String>>| {
            if !paragraph.is_empty() {
                blocks.push(Block::P(runs(&paragraph.join(" "))));
            }
            paragraph.clear();
            if let Some(list) = items.take() {
                blocks.push(Block::List(list.iter().map(|item| runs(item)).collect()));
            }
        };
    for line in clean.lines() {
        if line.trim().is_empty() {
            flush(&mut blocks, &mut paragraph, &mut items);
        } else if let Some(head) = line.strip_prefix("# ") {
            flush(&mut blocks, &mut paragraph, &mut items);
            blocks.push(Block::H1(runs(head.trim())));
        } else if let Some(head) = line.strip_prefix("## ") {
            flush(&mut blocks, &mut paragraph, &mut items);
            blocks.push(Block::H2(runs(head.trim())));
        } else if let Some(item) = line.strip_prefix("- ") {
            if !paragraph.is_empty() {
                flush(&mut blocks, &mut paragraph, &mut items);
            }
            items.get_or_insert_with(Vec::new).push(item.trim().to_owned());
        } else if line.starts_with("  ") && items.is_some() {
            if let Some(last) = items.as_mut().and_then(|list| list.last_mut()) {
                last.push(' ');
                last.push_str(line.trim());
            }
        } else {
            if items.is_some() {
                flush(&mut blocks, &mut paragraph, &mut items);
            }
            paragraph.push(line.trim().to_owned());
        }
    }
    flush(&mut blocks, &mut paragraph, &mut items);
    blocks
}

/// The article's width: `max-width: 64ch`, a `ch` being the width of a zero in the body face.
fn width(ui: &Ui) -> f32 {
    let one = ui.fonts.shape("0", &text::BODY).width;
    (one * 64.0 * 64.0).round() / 64.0
}

/// One piece of a line: some words in one of the three faces.
struct Piece {
    shaped: Shaped,
    colour: sk::Color4f,
    x: f32,
}

/// The runs of a block, broken into lines no wider than `room` where a space allows, each line
/// as pieces with their places. Words stick to what follows them up to the next space.
fn lay_out(
    ui: &Ui,
    runs: &[Run],
    room: f32,
    plain: sk::Color4f,
    strong: sk::Color4f,
    base: &TextStyle,
) -> Vec<Vec<Piece>> {
    let fonts = ui.fonts;
    let style_of = |run: &Run| {
        if run.code {
            TextStyle::new(Face::Mono, 400.0, base.size * 0.92, base.line)
        } else if run.strong {
            base.weight(600.0)
        } else {
            *base
        }
    };
    let colour_of = |run: &Run| if run.strong { strong } else { plain };
    // Words as lists of (text, run index).
    let mut words: Vec<Vec<(String, usize)>> = vec![Vec::new()];
    for (index, run) in runs.iter().enumerate() {
        for ch in run.text.chars() {
            let word = words.last_mut().expect("one word at least");
            match word.last_mut() {
                Some((so_far, at)) if *at == index => so_far.push(ch),
                _ => word.push((ch.to_string(), index)),
            }
            if ch == ' ' {
                words.push(Vec::new());
            }
        }
    }
    let measure = |line: &[(String, usize)]| -> f32 {
        let mut total = 0.0;
        for (at, (piece, index)) in line.iter().enumerate() {
            let piece = if at + 1 == line.len() { piece.trim_end() } else { piece.as_str() };
            total += fonts.shape(piece, &style_of(&runs[*index])).width;
        }
        total
    };
    let mut lines: Vec<Vec<(String, usize)>> = Vec::new();
    let mut now: Vec<(String, usize)> = Vec::new();
    for word in words {
        let mut candidate = now.clone();
        candidate.extend(word.iter().cloned());
        if !now.is_empty() && measure(&candidate) > room + 1.0 / 128.0 {
            lines.push(std::mem::take(&mut now));
            now = word;
        } else {
            now = candidate;
        }
    }
    lines.push(now);
    lines
        .into_iter()
        .map(|line| {
            let mut x = 0.0;
            let last = line.len().saturating_sub(1);
            line.into_iter()
                .enumerate()
                .map(|(at, (piece, index))| {
                    let piece = if at == last { piece.trim_end().to_owned() } else { piece };
                    let shaped = fonts.shape(&piece, &style_of(&runs[index]));
                    let put = Piece { colour: colour_of(&runs[index]), x, shaped };
                    x += put.shaped.width;
                    put
                })
                .collect()
        })
        .collect()
}

/// Runs of text as a block: lines of `base`, left aligned, in the soft or the strong ink.
fn flow(
    ui: &Ui,
    runs: &[Run],
    room: f32,
    plain: sk::Color4f,
    strong: sk::Color4f,
    base: TextStyle,
) -> Node {
    let lines = lay_out(ui, runs, room, plain, strong, &base);
    let line = base.line;
    // A line box is as the browser builds it: each run is an inline box of its own font, with
    // the line height shared out above and below its text, and the boxes meet on one
    // baseline. A `code` run (a smaller monospace font) can stand a pixel higher above or
    // lower under that baseline than the plain text, and the line box grows to hold it.
    let metrics: Vec<(f32, f32)> = lines
        .iter()
        .map(|pieces| {
            let above = |piece: &Piece| piece.shaped.baseline(0.0, line);
            let up = pieces.iter().map(above).fold(0.0_f32, f32::max);
            let down = pieces.iter().map(|piece| line - above(piece)).fold(0.0_f32, f32::max);
            if pieces.is_empty() { (line / 2.0, line) } else { (up, up + down) }
        })
        .collect();
    let high: f32 = metrics.iter().map(|(_, height)| height).sum();
    let mut node = Node::drawing(
        room,
        high,
        Box::new(move |canvas, rect| {
            let mut top = rect.top;
            for (pieces, (up, height)) in lines.iter().zip(&metrics) {
                for piece in pieces {
                    piece.shaped.draw(canvas, rect.left + piece.x, top + up, piece.colour);
                }
                top += height;
            }
        }),
    )
    .name("doc-text");
    node.style.flex_shrink = 0.0;
    node
}

/// The document as an article (`.doc`): its blocks 12 apart, no wider than 64 characters.
pub fn article(ui: &Ui, blocks: &[Block]) -> Node {
    let theme = ui.theme;
    let room = width(ui);
    let mut parts = Vec::new();
    for block in blocks {
        match block {
            Block::H1(runs) => {
                parts.push(flow(ui, runs, room, theme.fg, theme.fg, text::HEADING));
            }
            Block::H2(runs) => {
                let mut node = flow(ui, runs, room, theme.fg, theme.fg, text::STRONG);
                node.style.margin.top = length(space::S3);
                parts.push(node);
            }
            Block::P(runs) => {
                parts.push(flow(ui, runs, room, theme.fg_soft, theme.fg, text::BODY));
            }
            Block::List(items) => {
                // `padding-left: 5` steps with a disc marker outside each item.
                let inner = room - space::S5;
                let rows: Vec<Node> = items
                    .iter()
                    .map(|item| {
                        let body = flow(ui, item, inner, theme.fg_soft, theme.fg, text::BODY);
                        let ink = theme.fg_soft;
                        let marker = Node::drawing(
                            space::S5,
                            text::BODY.line,
                            Box::new(move |canvas, rect| {
                                // The disc a list marks its items with: 5 pixels, a little
                                // under the middle of the first line, before the text.
                                let mut paint = sk::Paint::new(ink, None);
                                paint.set_anti_alias(true);
                                let centre =
                                    (rect.right - 12.0, rect.top + text::BODY.line / 2.0 + 0.5);
                                canvas.draw_circle(centre, 2.5, &paint);
                            }),
                        );
                        Node::new(Style { display: Display::Flex, ..Style::default() })
                            .name("doc-item")
                            .children([marker, body])
                    })
                    .collect();
                parts.push(
                    Node::new(Style {
                        display: Display::Flex,
                        flex_direction: FlexDirection::Column,
                        gap: Size { width: zero(), height: length(space::S1) },
                        ..Style::default()
                    })
                    .name("doc-list")
                    .children(rows),
                );
            }
        }
    }
    Node::new(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        gap: Size { width: zero(), height: length(space::S3) },
        size: Size { width: length(room), height: auto() },
        max_size: Size { width: percent(1.0), height: auto() },
        ..Style::default()
    })
    .name("doc")
    .children(parts)
}

#[cfg(test)]
mod tests {
    use super::{Block, Run, parse, runs};

    fn run(text: &str, strong: bool, code: bool) -> Run {
        Run { text: text.into(), strong, code }
    }

    #[test]
    fn strong_and_code_split_a_line_into_runs() {
        assert_eq!(
            runs("a **b** `c` d"),
            [
                run("a ", false, false),
                run("b", true, false),
                run(" ", false, false),
                run("c", false, true),
                run(" d", false, false)
            ]
        );
    }

    #[test]
    fn headings_paragraphs_and_lists_are_read_and_comments_are_left_out() {
        let blocks =
            parse("<!-- header -->\n# Title\n\nOne\ntwo\n\n## Part\n- a\n  more\n- b\n\nEnd\n");
        assert_eq!(blocks.len(), 5);
        assert_eq!(blocks[0], Block::H1(vec![run("Title", false, false)]));
        assert_eq!(blocks[1], Block::P(vec![run("One two", false, false)]));
        assert_eq!(blocks[2], Block::H2(vec![run("Part", false, false)]));
        assert_eq!(
            blocks[3],
            Block::List(vec![vec![run("a more", false, false)], vec![run("b", false, false)]])
        );
        assert_eq!(blocks[4], Block::P(vec![run("End", false, false)]));
    }
}
