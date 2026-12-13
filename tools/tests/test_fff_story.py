"""Tests for the FanFicFare-to-Darkhold bundle helper.

Run with:
    python3 -m unittest discover -s tools/tests -p 'test_fff_story.py' -v
"""

from __future__ import annotations

import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import fff_story


def make_epub(path: Path) -> None:
    container = """<?xml version="1.0"?>
<container version="1.0"
  xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf"
      media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>
"""
    opf = """<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0">
  <manifest>
    <item id="one" href="chapter1.xhtml" media-type="application/xhtml+xml"/>
    <item id="two" href="chapter2.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine>
    <itemref idref="one"/>
    <itemref idref="two"/>
  </spine>
</package>
"""
    one = """<html><body><h1>Chapter One</h1><p>First body.</p></body></html>"""
    two = """<html><body><h1>Chapter Two</h1><p>Second body.</p></body></html>"""
    with zipfile.ZipFile(path, "w") as archive:
        archive.writestr("META-INF/container.xml", container)
        archive.writestr("OEBPS/content.opf", opf)
        archive.writestr("OEBPS/chapter1.xhtml", one)
        archive.writestr("OEBPS/chapter2.xhtml", two)


class BundleTests(unittest.TestCase):
    def test_epub_chapters_follow_the_spine(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            path = Path(td) / "story.epub"
            make_epub(path)
            chapters = fff_story.open_epub(path)
        self.assertEqual([c["title"] for c in chapters], ["Chapter One", "Chapter Two"])
        self.assertIn("First body.", chapters[0]["html"])
        self.assertIn("Second body.", chapters[1]["html"])

    def test_build_bundle_normalises_source_metadata(self) -> None:
        bundle = fff_story.build_bundle(
            "https://archiveofourown.org/works/92356871",
            {
                "title": "Vampiric Concerto",
                "author": "An Author",
                "status": "In-Progress",
                "datePublished": "2020-05-17",
                "numWords": "2,698",
                "tags": ["Fluff", "Fluff", ""],
                "warnings": ["No Archive Warnings Apply"],
                "characters": ["A"],
                "relationships": ["A/B"],
            },
            [{"title": "One", "html": "<p>body</p>"}],
        )
        self.assertEqual(bundle["title"], "Vampiric Concerto")
        self.assertEqual(bundle["status"], "ongoing")
        self.assertEqual(bundle["word_count"], 2698)
        self.assertEqual(bundle["published_at"], "2020-05-17T00:00:00Z")
        self.assertEqual(bundle["chapters"][0]["title"], "One")

    def test_a_generated_title_page_is_dropped(self) -> None:
        chapters = [
            {"title": "Story by Author", "html": "<h3>Story</h3><b>Summary:</b> blurb<br/><b>Published:</b> now"},
            {"title": "One", "html": "<p>real body</p>"},
        ]
        bundle = fff_story.build_bundle(
            "https://example.test/works/1",
            {"title": "Story", "author": "Author"},
            chapters,
        )
        self.assertEqual([c["title"] for c in bundle["chapters"]], ["One"])
        self.assertEqual(bundle["word_count"], 2)

    def test_ao3_subject_tags_and_ships_are_split(self) -> None:
        bundle = fff_story.build_bundle(
            "https://archiveofourown.org/works/1",
            {
                "title": "Story",
                "author": "Author",
                "subject_tags": ["Fluff, Angst", "In-Progress", "Last Update: 2024/08"],
                "characters": "A, B",
                "ships": "A/B, C & D",
                "warnings": "No Archive Warnings Apply",
            },
            [{"title": "One", "html": "<p>body</p>"}],
        )
        self.assertEqual(bundle["tags"], ["Fluff", "Angst"])
        self.assertEqual(bundle["characters"], ["A", "B"])
        self.assertEqual(bundle["relationships"], ["A/B", "C & D"])


    def test_a_stored_epub_path_is_read_without_a_network(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            path = Path(td) / "My_Story_by_An_Author-abc123.epub"
            make_epub(path)
            resolved = fff_story.resolve_local_epub(str(path))
            self.assertEqual(resolved, path)
            metadata = fff_story.epub_metadata(path)
            self.assertEqual(metadata["title"], "My Story")
            self.assertEqual(metadata["author"], "An Author")
            chapters = fff_story.open_epub(path)
        self.assertEqual(len(chapters), 2)


if __name__ == "__main__":
    unittest.main()
