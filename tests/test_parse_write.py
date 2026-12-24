"""Reading and writing: parse(), Document, Page, serialization and errors."""

from __future__ import annotations

import zlib

import pytest

from _support import V, minimal_document, two_page_document

import eikogram_pdf


def test_document_defaults():
    document = eikogram_pdf.Document()
    assert document.version is None
    assert document.trailer is None
    assert document.linearization is None
    assert document.xref is None
    assert document.pages() == []
    assert document.catalog() is None
    assert len(document) == 0
    assert document.objects == {}
    assert repr(document) == "Document(version=None, objects=0, pages=0)"


def test_build_write_parse_round_trip():
    document = minimal_document()
    document.version = "1.7"
    data = eikogram_pdf.write(document)
    assert data.startswith(b"%PDF-1.7\n")
    assert data.rstrip().endswith(b"%%EOF")

    parsed = eikogram_pdf.parse(data)
    assert parsed.version == "1.7"
    # The writer adds the cross-reference stream object (PDF 1.5+).
    assert len(parsed) == 5
    assert {1, 2, 3, 4} <= set(parsed.objects)

    pages = parsed.pages()
    assert len(pages) == 1
    page = parsed.page(0)
    assert page is not None
    assert page.index == 0
    assert page.oid == 3
    assert page.media_box == [0.0, 0.0, 612.0, 792.0]
    assert page.crop_box is None
    assert page.rotate == 0
    assert page.content_bytes() == b"0 0 100 100 re f"
    assert len(page.content_streams()) == 1
    assert page.resources is not None
    assert page.dict.get("Type").name == b"Page"
    assert page.document == parsed
    assert repr(page) == "Page(index=0, oid=3, media_box=[0.0, 0.0, 612.0, 792.0])"

    assert parsed.catalog().get("Type").name == b"Catalog"
    assert parsed.trailer.get("Root") == V.from_reference(1)
    assert parsed.object(1).value.get("Type").name == b"Catalog"
    assert parsed.object(1, 5) is None
    assert parsed.object(99) is None


def test_page_and_object_lookups():
    document = eikogram_pdf.parse(eikogram_pdf.write(two_page_document()))
    assert len(document.pages()) == 2
    assert document.page(0).oid == 3
    assert document.page(1).index == 1
    assert document.page(1).oid == 4
    assert document.page(2) is None
    assert document.page(-1) is None
    assert document.object(3).value.get("Type").name == b"Page"


def test_write_is_deterministic():
    document = minimal_document()
    first = eikogram_pdf.write(document)
    second = eikogram_pdf.write(document)
    assert first == second
    reparsed = eikogram_pdf.parse(first)
    assert eikogram_pdf.write(reparsed) == first


def test_to_bytes_restores_parseable_file():
    data = eikogram_pdf.write(minimal_document())
    parsed = eikogram_pdf.parse(data)
    restored = eikogram_pdf.to_bytes(parsed)
    assert restored.startswith(b"%PDF-")
    again = eikogram_pdf.parse(restored)
    assert again.pages()[0].content_bytes() == b"0 0 100 100 re f"


def test_parse_recovering_accepts_str_input():
    ascii_pdf = (
        b"%PDF-1.4\n1 0 obj\n<< /Type /Catalog >>\nendobj\n"
        b"trailer\n<< /Root 1 0 R >>\n%%EOF\n"
    )
    parsed = eikogram_pdf.parse_recovering(ascii_pdf.decode("ascii"))
    assert parsed.catalog().get("Type").name == b"Catalog"


def test_parse_recovering():
    data = eikogram_pdf.write(minimal_document())
    parsed = eikogram_pdf.parse_recovering(data)
    assert len(parsed.pages()) == 1


def test_serialize_value_and_indirect_object():
    assert eikogram_pdf.serialize(V.from_integer(5)) == b"5"
    assert eikogram_pdf.serialize(V.from_name("Type")) == b"/Type"
    assert eikogram_pdf.serialize(V.from_string(b"Hi")) == b"(Hi)"
    assert (
        eikogram_pdf.serialize(V.from_dictionary({"A": V.from_integer(1)}))
        == b"<<\n/A 1\n>>"
    )
    assert eikogram_pdf.serialize(V.from_array([V.from_integer(1)])) == b"[1]"

    obj = eikogram_pdf.Object.indirect(V.from_integer(5), 4, 0)
    blob = eikogram_pdf.serialize_indirect(obj)
    assert blob == b"4 0 obj\n5\nendobj\n"

    stream = eikogram_pdf.Object.indirect(V.from_stream({}, b"abc"), 7, 0)
    blob = eikogram_pdf.serialize_indirect(stream)
    assert blob == b"7 0 obj\n<<\n/Length 3\n>>\nstream\nabc\nendstream\nendobj\n"


def test_decode_stream_flate():
    compressed = zlib.compress(b"decoded payload")
    dictionary = V.from_dictionary({"Filter": V.from_name("FlateDecode")})
    assert eikogram_pdf.decode_stream(dictionary, compressed) == b"decoded payload"
    assert eikogram_pdf.decode_stream({"Filter": V.from_name("FlateDecode")}, compressed) == b"decoded payload"
    # A plain (Filter-less) stream passes through.
    assert eikogram_pdf.decode_stream({}, b"plain") == b"plain"


def test_parse_error_carries_typed_fields():
    with pytest.raises(eikogram_pdf.PdfError) as excinfo:
        eikogram_pdf.parse(b"not a pdf")
    error = excinfo.value
    assert isinstance(error, ValueError)
    assert error.kind == "malformed_pdf"
    assert error.position == 8
    assert error.recovered is False
    assert error.filter_name is None
    assert "malformed pdf at byte 8" in str(error)


def test_empty_input_fails_cleanly():
    with pytest.raises(eikogram_pdf.PdfError) as excinfo:
        eikogram_pdf.parse(b"")
    assert excinfo.value.kind == "malformed_pdf"
    assert excinfo.value.position == 0


def test_xref_section_access():
    data = eikogram_pdf.write(minimal_document())
    document = eikogram_pdf.parse(data)
    assert document.xref is not None
    entries = document.xref.entries
    assert len(entries) > 0
    entry = document.xref.entry(1)
    assert entry is not None
    assert entry.oid == 1
    assert entry.kind == "in_use"
    assert entry.offset is not None

    section = eikogram_pdf.XrefSection()
    section.add_in_use(1, 0, 9)
    section.add_free(2, 0, 0)
    section.add_compressed(3, 9, 0)
    assert len(section) == 3
    assert section.entry(1).offset == 9
    assert section.entry(2).kind == "free"
    assert section.entry(2).next_free == 0
    assert section.entry(3).kind == "compressed"
    assert section.entry(3).objstm_oid == 9
    assert section.entry(3).index == 0
    assert section.entry(99) is None
    section.add(4, 0, 100, True)
    assert section.entry(4).offset == 100
    section.add(5, 0, 7, False)
    assert section.entry(5).kind == "free"

    earlier = eikogram_pdf.XrefSection()
    earlier.add_in_use(1, 0, 1)
    earlier.add_in_use(6, 0, 6)
    section.merge_gaps(earlier)
    assert section.entry(1).offset == 9  # existing entry wins
    assert section.entry(6).offset == 6


def test_write_incremental_and_linearized_parse():
    data = eikogram_pdf.write(minimal_document())
    document = eikogram_pdf.parse(data)
    incremental = eikogram_pdf.write_incremental(data, document)
    assert incremental.startswith(data)
    assert len(eikogram_pdf.parse(incremental).pages()) == 1

    linearized = eikogram_pdf.write_linearized(document)
    reparsed = eikogram_pdf.parse(linearized)
    assert len(reparsed.pages()) == 1
    assert reparsed.linearization is not None
    assert reparsed.linearization.version
    assert repr(reparsed.linearization).startswith("Linearization(version=")


def test_document_trailer_setter_and_version_setter():
    document = minimal_document()
    document.version = "2.0"
    assert document.version == "2.0"
    document.version = None
    assert document.version is None
    document.trailer = None
    assert document.trailer is None
