"""Metadata builders: DocumentInfo, ViewerPreferences, page mode/layout."""

from __future__ import annotations

import pytest

from _support import V, minimal_document, two_page_document

import eikogram_pdf


def test_document_info_fields_and_set_info():
    info = eikogram_pdf.DocumentInfo(
        title="Manual",
        author="Ribose",
        subject="Testing",
        keywords="pdf,docs",
        creator="eikogram",
        producer="eikogram-pdf",
        creation_date="D:20260101000000Z",
        mod_date="D:20260102000000Z",
        trapped="false",
    )
    assert info.title == "Manual"
    assert info.author == "Ribose"
    assert info.trapped == "false"
    info.title = "Second Edition"
    assert info.title == "Second Edition"
    info.trapped = None
    assert info.trapped is None
    assert repr(info) == 'DocumentInfo(title="Second Edition")'

    info = eikogram_pdf.DocumentInfo(title="Manual", trapped="unknown")
    document = minimal_document()
    info_oid = document.set_info(info)
    assert info_oid == 5
    data = eikogram_pdf.write(document)
    parsed = eikogram_pdf.parse(data)
    reference = parsed.trailer.get("Info")
    assert reference.kind == "reference"
    assert reference.oid == info_oid
    info_dict = parsed.object(info_oid).value
    assert info_dict.get("Title").bytes == b"Manual"
    assert info_dict.get("Trapped").name == b"Unknown"

    # Replacing the info dictionary updates the same object number.
    assert document.set_info(eikogram_pdf.DocumentInfo(author="Someone")) == info_oid


def test_document_info_invalid_trapped():
    with pytest.raises(eikogram_pdf.PdfError):
        eikogram_pdf.DocumentInfo(trapped="sometimes")


def test_viewer_preferences_round_trip():
    preferences = eikogram_pdf.ViewerPreferences(
        hide_toolbar=True,
        hide_menubar=False,
        hide_window_ui=True,
        fit_window=True,
        center_window=True,
        display_doc_title=True,
        non_full_screen_page_mode="use_outlines",
        direction="right_to_left",
        print_scaling="none",
        duplex="duplex_flip_long_edge",
        pick_tray_by_pdf_size=True,
        print_page_range=[(1, 2), (4, 4)],
        num_copies=2,
    )
    assert preferences.hide_toolbar is True
    assert preferences.non_full_screen_page_mode == "use_outlines"
    assert preferences.direction == "right_to_left"
    assert preferences.print_scaling == "none"
    assert preferences.duplex == "duplex_flip_long_edge"
    assert preferences.print_page_range == [(1, 2), (4, 4)]
    assert preferences.num_copies == 2

    value = preferences.to_value()
    assert value.kind == "dictionary"
    assert value.get("HideToolbar").boolean is True
    assert value.get("NonFullScreenPageMode").name == b"UseOutlines"
    assert value.get("Duplex").name == b"DuplexFlipLongEdge"

    preferences.num_copies = 5
    assert preferences.num_copies == 5

    document = minimal_document()
    document.set_viewer_preferences(preferences)
    parsed = eikogram_pdf.parse(eikogram_pdf.write(document))
    stored = parsed.catalog().get("ViewerPreferences")
    assert stored.kind == "dictionary"
    assert stored.get("HideToolbar").boolean is True
    assert stored.get("NumCopies").integer == 5
    assert stored.get("Direction").name == b"R2L"


def test_viewer_preferences_rejects_unknown_values():
    with pytest.raises(eikogram_pdf.PdfError):
        eikogram_pdf.ViewerPreferences(direction="sideways")
    preferences = eikogram_pdf.ViewerPreferences()
    with pytest.raises(eikogram_pdf.PdfError):
        preferences.duplex = "triplex"


def test_page_mode_and_layout():
    document = two_page_document()
    document.set_page_mode("use_outlines")
    document.set_page_layout("two_column_left")
    parsed = eikogram_pdf.parse(eikogram_pdf.write(document))
    assert parsed.catalog().get("PageMode").name == b"UseOutlines"
    assert parsed.catalog().get("PageLayout").name == b"TwoColumnLeft"

    with pytest.raises(eikogram_pdf.PdfError, match="unknown page mode"):
        document.set_page_mode("sideways")
    with pytest.raises(eikogram_pdf.PdfError, match="unknown page layout"):
        document.set_page_layout("mosaic")


def test_metadata_requires_a_catalog():
    document = eikogram_pdf.Document()
    with pytest.raises(eikogram_pdf.PdfError) as excinfo:
        document.set_page_mode("use_none")
    assert excinfo.value.kind == "serialize"
