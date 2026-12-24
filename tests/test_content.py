"""Content streams: parse_content(), Operation, InlineImage."""

from __future__ import annotations

import pytest

from _support import V

import eikogram_pdf


def test_operators_and_operands():
    items = eikogram_pdf.parse_content(b"1 0 0 1 10 20 cm /F1 12 Tf (Hi) Tj")
    assert [item.kind for item in items] == ["operator"] * 3
    assert all(isinstance(item, eikogram_pdf.Operation) for item in items)

    cm, tf, tj = items[0], items[1], items[2]
    assert cm.operator == b"cm"
    assert [operand.kind for operand in cm.operands] == ["integer"] * 6
    assert cm.operands[4].integer == 10
    assert cm.position == 14
    assert tf.operator == b"Tf"
    assert tf.operands[0].name == b"F1"
    assert tf.operands[1].integer == 12
    assert tj.operator == b"Tj"
    assert tj.operands[0].bytes == b"Hi"
    assert repr(cm) == "Operation(operator=b'cm', operands=6, position=14)"


def test_quote_and_star_operators_stay_keywords():
    items = eikogram_pdf.parse_content(b"(a) ' (b) \" 0 f* W*")
    assert [item.operator for item in items] == [b"'", b'"', b"f*", b"W*"]


def test_comments_and_strings_do_not_leak_operators():
    items = eikogram_pdf.parse_content(b"% S in a comment\n(a S b) Tj")
    assert len(items) == 1
    assert items[0].operator == b"Tj"
    assert items[0].operands[0].bytes == b"a S b"


def test_inline_images_are_single_items_with_expanded_keys():
    items = eikogram_pdf.parse_content(
        b"q BI /W 2 /H 1 /CS /G /BPC 8 ID \x00\x40\x01 EI Q"
    )
    assert len(items) == 3
    assert items[0].kind == "operator" and items[0].operator == b"q"
    inline = items[1]
    assert inline.kind == "inline_image"
    assert isinstance(inline, eikogram_pdf.InlineImage)
    assert [key for key, _ in inline.header] == [
        b"Width",
        b"Height",
        b"ColorSpace",
        b"BitsPerComponent",
    ]
    assert inline.header[0][1].integer == 2
    assert inline.header[1][1].integer == 1
    assert inline.header[2][1].name == b"G"
    assert inline.header[3][1].integer == 8
    assert inline.data == b"\x00\x40\x01"
    assert items[2].operator == b"Q"
    assert repr(inline) == "InlineImage(header_keys=4, data_len=3)"


def test_unterminated_containers_are_syntax_errors():
    with pytest.raises(eikogram_pdf.PdfError) as excinfo:
        eikogram_pdf.parse_content(b"[1 2")
    assert excinfo.value.kind == "syntax"
    with pytest.raises(eikogram_pdf.PdfError):
        eikogram_pdf.parse_content(b"<</A 1")


def test_empty_content():
    assert eikogram_pdf.parse_content(b"") == []
