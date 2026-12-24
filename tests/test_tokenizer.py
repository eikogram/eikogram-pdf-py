"""The reading layer: Tokenizer, Token, Parser and Source."""

from __future__ import annotations

import pytest

from _support import minimal_document

import eikogram_pdf


def test_tokenizer_sequence():
    tokenizer = eikogram_pdf.Tokenizer(b"<< /Type /Catalog /Count 3 >>")
    assert tokenizer.pos == 0
    first = tokenizer.next_token()
    assert first.kind == "dict_open"
    assert first.value is None
    assert first.position == 0
    assert tokenizer.pos == 2

    # peek() does not consume.
    peeked = tokenizer.peek()
    assert peeked.kind == "name"
    assert peeked.value == b"Type"
    assert tokenizer.pos == 2
    assert tokenizer.next_token() == peeked

    kinds = []
    while True:
        token = tokenizer.next_token()
        if token is None:
            break
        kinds.append((token.kind, token.value))
    assert kinds == [
        ("name", b"Catalog"),
        ("name", b"Count"),
        ("integer", 3),
        ("dict_close", None),
    ]
    assert repr(tokenizer).startswith("Tokenizer(pos=")


def test_tokenizer_at_and_scalars():
    tokenizer = eikogram_pdf.Tokenizer.at(b"123 4.5 true false null name", 0)
    tokens = []
    while (token := tokenizer.next_token()) is not None:
        tokens.append((token.kind, token.value))
    assert tokens == [
        ("integer", 123),
        ("real", 4.5),
        ("true", None),
        ("false", None),
        ("null", None),
        ("keyword", b"name"),
    ]
    assert tokenizer.input == b"123 4.5 true false null name"
    assert repr(tokens)  # sanity: list of tuples

    # A string and a hex string decode to their bytes.
    tokenizer = eikogram_pdf.Tokenizer(b"(a b) <4869>")
    assert tokenizer.next_token().kind == "string"
    assert tokenizer.next_token().value == b"Hi"
    assert tokenizer.next_token() is None

    at = eikogram_pdf.Tokenizer.at(b"abc", 1)
    assert at.pos == 1
    assert at.next_token().value == b"bc"


def test_tokenizer_errors():
    with pytest.raises(eikogram_pdf.PdfError) as excinfo:
        eikogram_pdf.Tokenizer(b">").next_token()
    assert excinfo.value.kind == "lex"
    assert excinfo.value.position == 0

    with pytest.raises(eikogram_pdf.PdfError) as excinfo:
        eikogram_pdf.Tokenizer(b"(unterminated").next_token()
    assert excinfo.value.kind == "lex"
    assert excinfo.value.position == 0


def test_parser_values_and_indirect_objects():
    parser = eikogram_pdf.Parser(b"<< /Type /Catalog /Count 3 >>")
    value = parser.parse_value()
    assert value.kind == "dictionary"
    assert value.get("Type").name == b"Catalog"
    assert value.get("Count").integer == 3
    assert parser.parse_value() is None
    assert parser.tokenizer_position() == len(b"<< /Type /Catalog /Count 3 >>")

    reference_parser = eikogram_pdf.Parser(b"1 0 R")
    assert reference_parser.parse_value() == eikogram_pdf.Value.from_reference(1, 0)

    object_parser = eikogram_pdf.Parser(b"5 0 obj /X endobj")
    oid, gen, obj_value = object_parser.parse_indirect_object()
    assert (oid, gen) == (5, 0)
    assert obj_value.name == b"X"
    assert object_parser.parse_indirect_object() is None

    with pytest.raises(eikogram_pdf.PdfError):
        eikogram_pdf.Parser(b"[1 2").parse_value()


def test_source_class():
    data = eikogram_pdf.write(minimal_document())
    document = eikogram_pdf.Source.parse(data)
    assert document.version
    assert len(document.pages()) == 1
    assert eikogram_pdf.Source.to_bytes(document) == eikogram_pdf.to_bytes(document)
