"""Font embedding: TrueTypeFont, EmbeddedFont, Document.embed_*_font."""

from __future__ import annotations

import os

import pytest

from _support import minimal_document

import eikogram_pdf

FONT_CANDIDATES = [
    "/System/Library/Fonts/Supplemental/Arial.ttf",
    "/Library/Fonts/Arial Unicode.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
]


def find_font() -> bytes:
    for path in FONT_CANDIDATES:
        if os.path.exists(path):
            with open(path, "rb") as handle:
                return handle.read()
    pytest.skip("no TrueType font available on this machine")


def test_parse_font_metadata():
    data = find_font()
    font = eikogram_pdf.TrueTypeFont.parse(data)
    assert font.outline in ("true_type", "cff")
    assert font.is_cff is (font.outline == "cff")
    assert font.units_per_em > 0
    assert font.num_glyphs > 0
    assert isinstance(font.postscript_name, str)
    assert font.postscript_name
    assert repr(font).startswith("TrueTypeFont(outline=")

    # A plain sfnt font parses through the collection APIs as a single face.
    assert eikogram_pdf.TrueTypeFont.parse_face(data, 0).num_glyphs == font.num_glyphs
    collection = eikogram_pdf.TrueTypeFont.parse_collection(data)
    assert len(collection) == 1
    assert collection[0].num_glyphs == font.num_glyphs


def test_glyph_accessors_and_subset():
    data = find_font()
    font = eikogram_pdf.TrueTypeFont.parse(data)
    gid_a = font.glyph_id("A")
    assert gid_a is not None
    assert font.glyph_id(ord("A")) == gid_a
    assert font.glyph_id("☃") is None or isinstance(font.glyph_id("☃"), int)

    gid_b = font.glyph_id("B")
    assert gid_b is not None
    assert font.advance_width(gid_a) > 0
    # This font has no vertical metrics.
    assert font.advance_height(gid_a) is None
    assert font.vertical_origin(gid_a) is None
    assert len(font.glyph_data(gid_a)) > 0

    subset = font.subset({gid_a, gid_b})
    assert subset.startswith(data[:4]) or len(subset) > 0
    assert len(subset) < len(data)


def test_embed_font_round_trip():
    data = find_font()
    document = minimal_document(content=None)
    embedded = document.embed_true_type_font(0, "F1", data, "AB")
    assert embedded.font_oid > 0
    assert len(embedded.tag) == 6
    assert len(embedded.encoded) == 4  # two 2-byte codes
    assert embedded.hex() == "<" + embedded.encoded.hex().upper() + ">"
    assert [character for character, _ in embedded.glyphs] == ["A", "B"]
    assert repr(embedded).startswith("EmbeddedFont(font_oid=")

    reparsed = eikogram_pdf.parse(eikogram_pdf.write(document))
    font_resource = reparsed.page(0).font(b"F1")
    assert font_resource is not None
    assert font_resource.kind == "dictionary"
    assert font_resource.get("Subtype").name == b"Type0"
    assert font_resource.get("Encoding").name == b"Identity-H"

    # The collection-face path works on a plain sfnt font with face 0.
    second = minimal_document(content=None)
    face_embedded = second.embed_font_face(0, "F2", data, 0, "CD")
    assert face_embedded.font_oid > 0


def test_parse_rejects_non_font_data():
    with pytest.raises(eikogram_pdf.PdfError) as excinfo:
        eikogram_pdf.TrueTypeFont.parse(b"not a font")
    assert excinfo.value.kind == "serialize"

    with pytest.raises(eikogram_pdf.PdfError):
        eikogram_pdf.TrueTypeFont.parse_face(b"not a font", 0)


def test_embedding_unknown_glyph_raises():
    data = find_font()
    document = minimal_document(content=None)
    with pytest.raises(eikogram_pdf.PdfError, match="no glyph"):
        document.embed_true_type_font(0, "F1", data, "\U0001f9ff")
