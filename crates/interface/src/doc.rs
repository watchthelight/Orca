// <wtl> project: orca | file: crates/interface/src/doc.rs | author: watchthelight </wtl>
//! A document that came with Orca, the privacy policy or the terms (lib/doc.ts, ui/Doc.svelte):
//! the small part of Markdown docs/legal uses (headings, paragraphs, lists, `**strong**` and
//! `code`), read into blocks and drawn as text whose words break across the runs of a line.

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
pub fn runs(source: &str) -> Vec<Run> {
    let mut out = Vec::new();
    let (mut strong, mut code) = (false, false);
    let mut current = String::new();
    let chars: Vec<char> = source.chars().collect();
    let mut at = 0;
    let push = |out: &mut Vec<Run>, current: &mut String, strong: bool, code: bool| {
        if !current.is_empty() {
            out.push(Run { text: std::mem::take(current), strong, code });
        }
    };
    while at < chars.len() {
        if !code && chars[at] == '*' && chars.get(at + 1) == Some(&'*') {
            push(&mut out, &mut current, strong, code);
            strong = !strong;
            at += 2;
        } else if chars[at] == '`' {
            push(&mut out, &mut current, strong, code);
            code = !code;
            at += 1;
        } else {
            current.push(chars[at]);
            at += 1;
        }
    }
    push(&mut out, &mut current, strong, code);
    out
}

/// The text without its HTML comments (the file header), one string.
fn without_comments(source: &str) -> String {
    let mut out = String::new();
    let mut rest = source;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        match rest[start..].find("-->") {
            Some(end) => rest = &rest[start + end + 3..],
            None => {
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The blocks of a document.
pub fn parse(source: &str) -> Vec<Block> {
    let cleaned = without_comments(source);
    let mut blocks = Vec::new();
    let mut paragraph: Vec<String> = Vec::new();
    let mut items: Option<Vec<String>> = None;
    fn flush(
        blocks: &mut Vec<Block>,
        paragraph: &mut Vec<String>,
        items: &mut Option<Vec<String>>,
    ) {
        if !paragraph.is_empty() {
            blocks.push(Block::P(runs(&paragraph.join(" "))));
        }
        paragraph.clear();
        if let Some(list) = items.take() {
            blocks.push(Block::List(list.iter().map(|each| runs(each)).collect()));
        }
    }
    for line in cleaned.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.trim().is_empty() {
            flush(&mut blocks, &mut paragraph, &mut items);
        } else if let Some(rest) = line.strip_prefix("# ") {
            flush(&mut blocks, &mut paragraph, &mut items);
            blocks.push(Block::H1(runs(rest.trim())));
        } else if let Some(rest) = line.strip_prefix("## ") {
            flush(&mut blocks, &mut paragraph, &mut items);
            blocks.push(Block::H2(runs(rest.trim())));
        } else if let Some(rest) = line.strip_prefix("- ") {
            if !paragraph.is_empty() {
                flush(&mut blocks, &mut paragraph, &mut items);
            }
            items.get_or_insert_with(Vec::new).push(rest.trim().to_owned());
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

/// A stretch of text in one style and color: what a line is made of.
#[derive(Clone, Debug)]
pub struct Seg {
    pub text: String,
    pub style: TextStyle,
    pub colour: sk::Color4f,
}

impl Seg {
    pub fn new(text: impl Into<String>, style: TextStyle, colour: sk::Color4f) -> Self {
        Self { text: text.into(), style, colour }
    }
}

/// One piece of a word: a stretch of one segment.
struct Piece {
    shaped: Shaped,
    colour: sk::Color4f,
    /// Set in another face than the paragraph's own.
    other: bool,
}

/// A word, with the width of the space after it (in the face of the run it ends in).
struct Word {
    pieces: Vec<Piece>,
    width: f32,
    gap: f32,
}

fn code_style(base: &TextStyle) -> TextStyle {
    TextStyle::new(Face::Mono, 400.0, base.size * 0.92, base.line)
}

/// The words of some segments, broken at spaces and not between the segments of a word.
fn words(ui: &Ui, segs: &[Seg], face: Face) -> Vec<Word> {
    let mut out: Vec<Word> = Vec::new();
    let mut open = false;
    for seg in segs {
        let style = seg.style;
        let gap = ui.fonts.shape(" ", &style).width;
        let mut first = true;
        for part in seg.text.split(' ') {
            if !first {
                // A space ended the word before this part.
                if let Some(last) = out.last_mut() {
                    last.gap = gap;
                }
                open = false;
            }
            first = false;
            if !part.is_empty() {
                let shaped = ui.fonts.shape(part, &style);
                if open {
                    if let Some(last) = out.last_mut() {
                        last.width += shaped.width;
                        last.pieces.push(Piece {
                            shaped,
                            colour: seg.colour,
                            other: seg.style.face != face,
                        });
                    }
                } else {
                    out.push(Word {
                        width: shaped.width,
                        pieces: vec![Piece {
                            shaped,
                            colour: seg.colour,
                            other: seg.style.face != face,
                        }],
                        gap: 0.0,
                    });
                    open = true;
                }
            }
        }
    }
    out
}

/// A paragraph of runs, set in `base` over `width` pixels: its box is as tall as its lines.
pub fn rich(ui: &Ui, runs: &[Run], base: TextStyle, colour: sk::Color4f, width: f32) -> Node {
    let segs: Vec<Seg> = runs
        .iter()
        .map(|run| {
            if run.code {
                Seg::new(run.text.clone(), code_style(&base), colour)
            } else if run.strong {
                Seg::new(run.text.clone(), base.weight(600.0), ui.theme.fg)
            } else {
                Seg::new(run.text.clone(), base, colour)
            }
        })
        .collect();
    segs_node(ui, &segs, base, width)
}

/// Text of several styles on shared baselines, broken into lines over `width` pixels. `base` is
/// the style whose line box and baseline the lines have.
pub fn segs_node(ui: &Ui, segs: &[Seg], base: TextStyle, width: f32) -> Node {
    let all = words(ui, segs, base.face);
    // Lines of (word index, x).
    let mut lines: Vec<Vec<(usize, f32)>> = vec![Vec::new()];
    let mut x = 0.0;
    for (at, word) in all.iter().enumerate() {
        let fits = x + word.width <= width + 1.0 / 128.0;
        if !fits && x > 0.0 {
            lines.push(Vec::new());
            x = 0.0;
        }
        if let Some(line) = lines.last_mut() {
            line.push((at, x));
        }
        x += word.width + word.gap;
    }
    let line = base.line;
    // A line with a stretch in another face (a `code` in a paragraph) is a pixel taller in the
    // page, below its baseline: the two faces do not sit on the line box alike.
    let mut tops = Vec::with_capacity(lines.len());
    let mut total = 0.0;
    for placed in &lines {
        tops.push(total);
        let other = placed.iter().any(|(at, _)| all[*at].pieces.iter().any(|piece| piece.other));
        total += line + if other { 1.0 } else { 0.0 };
    }
    let reference = ui.fonts.shape("0", &base);
    let mut node = Node::drawing(
        width,
        total,
        Box::new(move |canvas, rect| {
            for (row, placed) in lines.iter().enumerate() {
                let top = rect.top + tops[row];
                let baseline = reference.baseline(top, line);
                for (at, x) in placed {
                    let mut pen = rect.left + x;
                    for piece in &all[*at].pieces {
                        piece.shaped.draw(canvas, pen, baseline, piece.colour);
                        pen += piece.shaped.width;
                    }
                }
            }
        }),
    )
    .name("doc-text");
    node.style.size.width = percent(1.0);
    node.style.max_size.width = length(width);
    node
}

/// `max-width: 64ch` of the body face, as the page lays it out.
pub fn measure(ui: &Ui) -> f32 {
    let one = ui.fonts.shape("0", &text::BODY).width;
    ((one * 64.0 * 64.0).round() / 64.0).min(560.0)
}

/// The bullet of a list item (`list-style: disc`): a small disc in the padding.
fn bullet(colour: sk::Color4f) -> Node {
    let mut node = Node::drawing(
        5.0,
        text::BODY.line,
        Box::new(move |canvas, rect| {
            let mut paint = sk::Paint::new(colour, None);
            paint.set_anti_alias(true);
            canvas.draw_circle((rect.left + 2.5, rect.top + 10.5), 2.5, &paint);
        }),
    )
    .name("bullet");
    node.style.position = Position::Absolute;
    node.style.inset = Rect { left: length(-15.0), top: zero(), right: auto(), bottom: auto() };
    node
}

/// The document as a column (`.doc`): its blocks 12 apart.
pub fn doc(ui: &Ui, source: &str) -> Node {
    let theme = ui.theme;
    let width = measure(ui);
    let mut rows = Vec::new();
    for block in parse(source) {
        match block {
            Block::H1(each) => rows.push(rich(ui, &each, text::HEADING, theme.fg, width)),
            Block::H2(each) => {
                let mut node = rich(ui, &each, text::STRONG, theme.fg, width);
                node.style.margin.top = length(space::S3);
                rows.push(node);
            }
            Block::P(each) => rows.push(rich(ui, &each, text::BODY, theme.fg_soft, width)),
            Block::List(items) => {
                let inside = width - space::S5;
                let kids: Vec<Node> = items
                    .iter()
                    .map(|item| {
                        Node::new(Style {
                            position: Position::Relative,
                            display: Display::Block,
                            ..Style::default()
                        })
                        .name("doc-item")
                        .children([
                            bullet(theme.fg_soft),
                            rich(ui, item, text::BODY, theme.fg_soft, inside),
                        ])
                    })
                    .collect();
                rows.push(
                    Node::new(Style {
                        display: Display::Grid,
                        gap: Size { width: zero(), height: length(space::S1) },
                        padding: Rect { left: length(space::S5), ..Rect::zero() },
                        ..Style::default()
                    })
                    .name("doc-list")
                    .children(kids),
                );
            }
        }
    }
    Node::new(Style {
        display: Display::Grid,
        gap: Size { width: zero(), height: length(space::S3) },
        max_size: Size { width: length(width), height: auto() },
        ..Style::default()
    })
    .name("doc")
    .children(rows)
}

#[cfg(test)]
mod tests {
    use super::{Block, Run, parse, runs};

    fn run(text: &str, strong: bool, code: bool) -> Run {
        Run { text: text.into(), strong, code }
    }

    #[test]
    fn strong_and_code_make_runs() {
        assert_eq!(
            runs("a **b** `c` d"),
            [
                run("a ", false, false),
                run("b", true, false),
                run(" ", false, false),
                run("c", false, true),
                run(" d", false, false),
            ]
        );
    }

    #[test]
    fn stars_inside_code_are_text() {
        assert_eq!(runs("`**`"), [run("**", false, true)]);
    }

    #[test]
    fn blocks_are_read_as_the_page_reads_them() {
        let source = "<!-- header -->\n# Title\n\nOne\ntwo.\n\n## Part\n- a\n  more\n- b\nafter\n";
        let blocks = parse(source);
        assert_eq!(blocks[0], Block::H1(vec![run("Title", false, false)]));
        assert_eq!(blocks[1], Block::P(vec![run("One two.", false, false)]));
        assert_eq!(blocks[2], Block::H2(vec![run("Part", false, false)]));
        assert_eq!(
            blocks[3],
            Block::List(vec![vec![run("a more", false, false)], vec![run("b", false, false)]])
        );
        assert_eq!(blocks[4], Block::P(vec![run("after", false, false)]));
        assert_eq!(blocks.len(), 5);
    }

    #[test]
    fn the_shipped_policies_have_a_title_and_no_stray_marks() {
        for source in [
            include_str!("../../../docs/legal/privacy.md"),
            include_str!("../../../docs/legal/terms.md"),
        ] {
            let blocks = parse(source);
            assert!(matches!(blocks.first(), Some(Block::H1(_))));
            for block in &blocks {
                let all: Vec<&Run> = match block {
                    Block::H1(r) | Block::H2(r) | Block::P(r) => r.iter().collect(),
                    Block::List(items) => items.iter().flatten().collect(),
                };
                assert!(all.iter().all(|r| !r.text.contains("**") && !r.text.contains('`')));
            }
        }
    }
}
