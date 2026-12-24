"""The Eikogram drawing projection: page_to_drawing, drawing_to_document."""

from __future__ import annotations

import pytest

from _support import minimal_document

import eikogram_pdf


def test_loss_report_api():
    report = eikogram_pdf.LossReport()
    assert report.is_faithful is True
    assert report.entries == []
    assert len(report) == 0
    assert str(report) == "faithful projection"

    report.push("clip", "clip approximated")
    assert report.is_faithful is False
    assert len(report) == 1
    assert report.entries[0].code == "clip"
    assert report.entries[0].detail == "clip approximated"
    assert "clip: clip approximated" in str(report)
    assert repr(report) == "LossReport(entries=1)"
    assert repr(report.entries[0]) == "LossEntry(code=\"clip\", detail=\"clip approximated\")"

    other = eikogram_pdf.LossReport.loss("font", "font substituted")
    assert len(other) == 1
    report.merge(other)
    assert [entry.code for entry in report.entries] == ["clip", "font"]
    assert len(report) == 2


def test_page_to_drawing_is_faithful_for_a_filled_rectangle():
    document = minimal_document(content=b"0 0 100 100 re f")
    projected = eikogram_pdf.page_to_drawing(document.page(0))
    assert projected.is_faithful is True
    assert projected.loss.is_faithful is True
    assert projected.loss.entries == []

    drawing = projected.drawing
    assert drawing.width == 612.0
    assert drawing.height == 792.0
    assert drawing.scale == 1
    assert drawing.preamble == (0.0, 0.0)
    assert drawing.item_count == 1
    assert drawing.item_kinds == ["draw"]
    assert len(drawing) == 1
    assert repr(drawing) == "Drawing(width=612.0, height=792.0, items=1)"
    assert repr(projected) == "ProjectedDrawing(items=1, faithful=True)"


def test_document_to_drawing_projects_first_page():
    projected = eikogram_pdf.document_to_drawing(minimal_document())
    assert projected.is_faithful is True
    assert projected.drawing.item_count == 1
    # The page's own to_drawing() applies the faithful-or-error contract.
    drawing = minimal_document().page(0).to_drawing()
    assert drawing == projected.drawing


def test_drawing_to_document_lowering():
    document = minimal_document(content=b"0 0 100 100 re f")
    projected = eikogram_pdf.page_to_drawing(document.page(0))
    lowered = eikogram_pdf.drawing_to_document(projected.drawing)
    assert lowered.is_faithful is True
    assert lowered.loss.is_faithful is True
    assert repr(lowered) == f"LoweredDocument(objects={len(lowered.document)}, faithful=True)"
    assert len(lowered.document.pages()) == 1

    lowered_document = eikogram_pdf.Document.from_drawing(projected.drawing)
    assert len(lowered_document.pages()) == 1

    # The lowered document writes and parses again.
    reparsed = eikogram_pdf.parse(eikogram_pdf.write(lowered.document))
    assert len(reparsed.pages()) == 1


def test_document_to_drawing_of_empty_document_raises_projection_error():
    with pytest.raises(eikogram_pdf.ProjectionError) as excinfo:
        eikogram_pdf.document_to_drawing(eikogram_pdf.Document())
    error = excinfo.value
    assert isinstance(error, ValueError)
    assert [entry.code for entry in error.losses] == ["no-pages"]
    assert error.losses[0].detail == "the document has no page to project"
    assert "no-pages" in str(error)


def test_lossy_projection_reports_loss_and_to_drawing_raises():
    document = minimal_document(content=b"BT /F1 12 Tf (Hi) Tj ET")
    projected = eikogram_pdf.page_to_drawing(document.page(0))
    assert projected.is_faithful is False
    codes = {entry.code for entry in projected.loss.entries}
    assert "font-missing" in codes

    with pytest.raises(eikogram_pdf.ProjectionError) as excinfo:
        document.page(0).to_drawing()
    assert excinfo.value.losses
    with pytest.raises(eikogram_pdf.ProjectionError):
        document.to_drawing()
    with pytest.raises(eikogram_pdf.ProjectionError):
        eikogram_pdf.Document.from_drawing(projected.drawing)
