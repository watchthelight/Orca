#!/usr/bin/env python3
# <wtl> project: orca | file: scripts/test_slop_lint.py | author: watchthelight </wtl>
"""Tests for slop_lint.py: what it must catch, and the false alarms it must not raise.

  python -I scripts/test_slop_lint.py
"""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import slop_lint as lint  # noqa: E402


def prose(text: str, rel: str = "docs/note.md"):
    return lint.lint_text(rel, text, prose=True, ascii_rule=True)


class Phrases(unittest.TestCase):
    def test_catches_the_listed_tells(self):
        hard, _ = prose("It's worth noting that the queue moved.\nWe delve into it.\n")
        self.assertEqual(len(hard), 2)

    def test_whole_words_only(self):
        for text in ("Orca works as an aid to memory.", "The file was generated without a template.",
                     "Unlock the queue in Settings.", "Delved is not a word we use."):
            hard, _ = prose(text + "\n")
            self.assertEqual(hard, [], text)

    def test_allow_marker_needs_the_phrase_and_a_reason(self):
        line = 'The paper calls it "a testament to" care. '
        hard, _ = prose(line + "<!-- slop-lint: allow a testament to -- a quotation -->\n")
        self.assertEqual(hard, [])
        hard, _ = prose(line + "<!-- slop-lint: allow a testament to -->\n")
        self.assertEqual(len(hard), 1)

    def test_code_spans_in_markdown_are_not_read(self):
        hard, _ = prose("The lint bans `delve` and `game changer`.\n")
        self.assertEqual(hard, [])


class Characters(unittest.TestCase):
    def test_non_ascii_and_control_characters(self):
        hard, _ = prose("a \u2014 b\n")
        self.assertIn("em dash", hard[0])
        hard, _ = prose("bell \x07 here\n")
        self.assertIn("control character", hard[0])

    def test_tabs_and_fenced_code_pass(self):
        hard, _ = prose("a\tb\n```\n\u2192 drawn by a program\n```\n")
        self.assertEqual(hard, [])


class Tricolons(unittest.TestCase):
    def test_short_sentences_closing_a_paragraph(self):
        _, soft = prose("We built it over a week of evenings. It runs. It syncs. It ships.\n")
        self.assertEqual(len(soft), 1)

    def test_code_blocks_are_not_prose(self):
        _, soft = prose("Run it like this:\n\n```\na. b. c. d.\n```\n")
        self.assertEqual(soft, [])


class Interface(unittest.TestCase):
    def lint(self, name: str, text: str):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / name
            path.write_text(text, encoding="utf-8")
            rel = "apps/desktop/src/strings/x.ts" if name.endswith(".ts") else "apps/desktop/src/X.svelte"
            original = lint.rel_of
            lint.rel_of = lambda _p: rel
            try:
                return lint.lint_file(path)
            finally:
                lint.rel_of = original

    def test_svelte_markup_is_read(self):
        hard, _ = self.lint("X.svelte", '<script>\n  const a = !b;\n</script>\n<p title="Join the party">Done!</p>\n')
        messages = " ".join(hard)
        self.assertIn("'party'", messages)
        self.assertIn("exclamation", messages)
        self.assertTrue(all(":4:" in h for h in hard), hard)

    def test_svelte_code_and_comments_are_not_interface_text(self):
        hard, _ = self.lint("X.svelte", "<!-- room for the question -->\n{#if !open}\n  <p>{a !== b}</p>\n{/if}\n"
                            "<style>\n  .room { color: red; }\n</style>\n")
        self.assertEqual(hard, [])

    def test_catalog_literals(self):
        hard, _ = self.lint("x.ts", 'export const s = {\n  a: "Welcome to ORCA",\n  b: `A \\u2014 B`,\n'
                            '  c: "Connecting\\u2026",\n  d: x !== y,\n};\n')
        messages = " ".join(hard)
        self.assertIn("ORCA", messages)
        self.assertIn("em dash", messages)
        self.assertNotIn("ellipsis", messages)
        self.assertNotIn("exclamation", messages)

    def test_single_quoted_catalog_values(self):
        hard, _ = self.lint("x.ts", "export const s = {\n  a: 'Join the party',\n  b: 'Done!',\n};\n")
        messages = " ".join(hard)
        self.assertIn("'party'", messages)
        self.assertIn("exclamation", messages)

    def test_apostrophes_in_catalog_comments_open_no_string(self):
        hard, _ = self.lint("x.ts", "// the listener's party line, a comment!\nexport const s = { a: \"Fine\" };\n")
        self.assertEqual(hard, [])

    def test_literals_in_braces_are_on_screen(self):
        hard, _ = self.lint("X.svelte", "<p>{open ? 'Join the room' : \"Done!\"}</p>\n")
        messages = " ".join(hard)
        self.assertIn("'room'", messages)
        self.assertIn("exclamation", messages)

    def test_single_quoted_attributes_are_read(self):
        hard, _ = self.lint("X.svelte", "<button title='Leave the lobby'>x</button>\n")
        self.assertIn("'lobby'", " ".join(hard))


class Commits(unittest.TestCase):
    def commit(self, text: str):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "COMMIT_EDITMSG"
            path.write_text(text, encoding="utf-8")
            return lint.lint_commit(path)

    def test_trailers_are_refused(self):
        hard, _ = self.commit("queue: one\n\nbody\n\nCo-Authored-By: someone\n")
        self.assertTrue(any("trailers" in h for h in hard))

    def test_the_diff_below_the_scissors_is_not_read(self):
        text = "queue: one\n\n# ------------------------ >8 ------------------------\n+ a \u2014 b delve\n"
        hard, _ = self.commit(text)
        self.assertEqual(hard, [])

    def test_subject_rules(self):
        hard, _ = self.commit("Queue: One.\n")
        self.assertEqual(len(hard), 2)


if __name__ == "__main__":
    unittest.main()
