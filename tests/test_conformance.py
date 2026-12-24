"""Conformance: write_conforming, write_pdfa4/pdfua2/wtpdf, validate."""

from __future__ import annotations

import pytest

from _support import minimal_document

import eikogram_pdf


def test_plain_document_reports_missing_declarations():
    document = minimal_document()
    pdfa = eikogram_pdf.validate(document, "pdfa4")
    assert pdfa
    codes = {diagnostic.code for diagnostic in pdfa}
    assert "PDFA4-004" in codes
    assert "PDFA4-007" in codes
    assert all(diagnostic.severity == "error" for diagnostic in pdfa)
    assert all(diagnostic.message for diagnostic in pdfa)
    assert repr(pdfa[0]) == f"Diagnostic(code='{pdfa[0].code}', severity='error')"
    assert eikogram_pdf.conforms(document, "pdfa4") is False

    ua2 = eikogram_pdf.validate(document, "pdfua2")
    ua2_codes = {diagnostic.code for diagnostic in ua2}
    assert "PDFUA2-002" in ua2_codes
    assert "PDFUA2-005" in ua2_codes

    wtpdf = eikogram_pdf.validate(document, "wtpdf")
    assert "WTPDF-004" in {diagnostic.code for diagnostic in wtpdf}


def test_write_conforming_produces_conforming_documents():
    cases = [
        (eikogram_pdf.Conformance(pdfa4="basic"), ["pdfa4"]),
        (eikogram_pdf.Conformance(pdfa4="engineering"), ["pdfa4"]),
        (eikogram_pdf.Conformance(pdfa4="file_attachments"), ["pdfa4"]),
        (eikogram_pdf.Conformance(pdfua2=True), ["pdfua2"]),
        (eikogram_pdf.Conformance(wtpdf="reuse"), ["wtpdf"]),
        (eikogram_pdf.Conformance(wtpdf="accessibility"), ["wtpdf"]),
        (
            eikogram_pdf.Conformance(pdfa4="basic", pdfua2=True, wtpdf="reuse", lang="en"),
            ["pdfa4", "pdfua2", "wtpdf"],
        ),
    ]
    for conformance, profiles in cases:
        data = eikogram_pdf.write_conforming(minimal_document(), conformance)
        assert data.startswith(b"%PDF-2.0")
        document = eikogram_pdf.parse(data)
        for profile in profiles:
            diagnostics = eikogram_pdf.validate(document, profile)
            assert diagnostics == [], (conformance, profile, diagnostics)
            assert eikogram_pdf.conforms(document, profile)


def test_convenience_pdf_writers():
    document = minimal_document()
    for level in ("basic", "engineering", "file_attachments"):
        parsed = eikogram_pdf.parse(eikogram_pdf.write_pdfa4(document, level))
        assert eikogram_pdf.conforms(parsed, "pdfa4")
    # The default level is "basic".
    assert eikogram_pdf.conforms(eikogram_pdf.parse(eikogram_pdf.write_pdfa4(document)), "pdfa4")

    parsed = eikogram_pdf.parse(eikogram_pdf.write_pdfua2(document))
    assert eikogram_pdf.conforms(parsed, "pdfua2")

    for level in ("reuse", "accessibility"):
        parsed = eikogram_pdf.parse(eikogram_pdf.write_wtpdf(document, level))
        assert eikogram_pdf.conforms(parsed, "wtpdf")


def test_conformance_options_are_mutable():
    conformance = eikogram_pdf.Conformance()
    assert conformance.pdfa4 is None
    assert conformance.pdfua2 is False
    assert conformance.wtpdf is None
    assert conformance.lang == "en"

    conformance.pdfa4 = "basic"
    conformance.wtpdf = "reuse"
    conformance.pdfua2 = True
    conformance.lang = "fr"
    assert conformance.pdfa4 == "basic"
    assert conformance.wtpdf == "reuse"
    assert conformance.pdfua2 is True
    assert conformance.lang == "fr"
    assert repr(conformance) == "Conformance(pdfa4=\"basic\", pdfua2=True, wtpdf=\"reuse\", lang=\"fr\")"

    conformance.pdfa4 = None
    assert conformance.pdfa4 is None

    with pytest.raises(eikogram_pdf.PdfError):
        conformance.pdfa4 = "enterprise"
    with pytest.raises(eikogram_pdf.PdfError):
        conformance.wtpdf = "strict"


def test_unknown_profile_raises():
    document = minimal_document()
    with pytest.raises(eikogram_pdf.PdfError, match="unknown conformance profile"):
        eikogram_pdf.validate(document, "pdfx")
    with pytest.raises(eikogram_pdf.PdfError, match="unknown conformance profile"):
        eikogram_pdf.conforms(document, "pdfx")
