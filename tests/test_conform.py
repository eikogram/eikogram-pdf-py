"""Conformance lens: conform() and the diagnostics-v1 Report."""

from __future__ import annotations

import json

import pytest

from _support import minimal_document

import eikogram_pdf

# The report is produced by the eikogram-pdf Rust crate, whose producer
# version is that crate's own version, independent of this Python package's
# version (eikogram_pdf.__version__).
ENGINE_VERSION = "0.1.2"


def test_conform_accepts_bytes_bytearray_and_document():
    document = minimal_document()
    data = eikogram_pdf.to_bytes(document)

    from_bytes = eikogram_pdf.conform(data)
    from_bytearray = eikogram_pdf.conform(bytearray(data))
    from_document = eikogram_pdf.conform(document)

    for report in (from_bytes, from_bytearray, from_document):
        assert isinstance(report, eikogram_pdf.Report)
        assert report.valid is True
        assert report.producer_name == "eikogram-pdf"
        assert report.producer_version == ENGINE_VERSION
        assert report.profile_id == "structural"
        assert report.errors == 0
        assert report.warnings == 0
        assert report.infos == 0
    assert from_bytes.to_json() == from_bytearray.to_json()
    assert from_bytes.to_dict() == from_document.to_dict()


def test_default_profile_is_structural():
    data = eikogram_pdf.to_bytes(minimal_document())

    report = eikogram_pdf.conform(data)
    assert report.profile_id == "structural"
    assert report.valid is True

    document = report.to_dict()
    assert document["profile"] == {"id": "structural", "citations": []}
    assert document["diagnostics"] == []
    assert document["summary"] == {"errors": 0, "warnings": 0, "infos": 0}

    explicit = eikogram_pdf.conform(data, "structural")
    assert explicit.to_json() == report.to_json()


@pytest.mark.parametrize(
    ("name", "report_id"),
    [("pdfa4", "pdf-a-4"), ("pdfua2", "pdf-ua-2"), ("wtpdf", "wtpdf-1-0")],
)
def test_profile_by_argument_name_and_by_report_id(name: str, report_id: str):
    data = eikogram_pdf.to_bytes(minimal_document())

    by_name = eikogram_pdf.conform(data, name)
    by_id = eikogram_pdf.conform(data, report_id)
    by_id_document = eikogram_pdf.conform(minimal_document(), report_id)

    assert by_name.profile_id == report_id
    assert by_id.profile_id == report_id
    assert by_id_document.profile_id == report_id
    assert by_name.valid is False
    assert by_name.errors > 0
    assert by_name.errors == len(by_name.to_dict()["diagnostics"])
    assert by_name.to_json() == by_id.to_json()
    assert by_name.to_dict() == by_id_document.to_dict()
    assert by_name.to_dict()["profile"]["citations"]


@pytest.mark.parametrize(
    ("conformance", "profile"),
    [
        (eikogram_pdf.Conformance(pdfa4="basic"), "pdfa4"),
        (eikogram_pdf.Conformance(pdfua2=True), "pdfua2"),
        (eikogram_pdf.Conformance(wtpdf="reuse"), "wtpdf"),
    ],
)
def test_conforming_document_is_valid(conformance: eikogram_pdf.Conformance, profile: str):
    data = eikogram_pdf.write_conforming(minimal_document(), conformance)

    from_bytes = eikogram_pdf.conform(data, profile)
    from_document = eikogram_pdf.conform(eikogram_pdf.parse(data), profile)

    for report in (from_bytes, from_document):
        assert report.valid is True
        assert report.errors == 0
        assert report.warnings == 0
        assert report.infos == 0
        assert report.to_dict()["diagnostics"] == []
    assert from_bytes.to_json() == from_document.to_json()


def test_report_json_and_dict_round_trip():
    data = eikogram_pdf.to_bytes(minimal_document())
    report = eikogram_pdf.conform(data, "pdfa4")

    text = report.to_json()
    assert text.endswith("\n")
    parsed = json.loads(text)
    assert report.to_dict() == parsed
    assert parsed["schema_version"] == 1
    assert parsed["producer"] == {"name": "eikogram-pdf", "version": ENGINE_VERSION}
    assert parsed["profile"]["id"] == "pdf-a-4"
    assert parsed["valid"] is False
    assert parsed["summary"] == {
        "errors": report.errors,
        "warnings": report.warnings,
        "infos": report.infos,
    }
    assert parsed["summary"]["errors"] == len(parsed["diagnostics"]) > 0
    for diagnostic in parsed["diagnostics"]:
        assert diagnostic["requirement_id"] == f"pdf.{diagnostic['kind']}"
        assert diagnostic["severity"] in ("error", "warning")
        assert diagnostic["message"]


def test_report_repr():
    data = eikogram_pdf.to_bytes(minimal_document())
    report = eikogram_pdf.conform(data, "pdfa4")
    assert repr(report) == (
        f'Report(valid=False, profile_id="pdf-a-4", errors={report.errors}, '
        f"warnings={report.warnings}, infos={report.infos})"
    )


def test_unknown_profile_raises():
    data = eikogram_pdf.to_bytes(minimal_document())
    with pytest.raises(eikogram_pdf.PdfError, match="unknown profile") as caught:
        eikogram_pdf.conform(data, "pdfx")
    assert isinstance(caught.value, ValueError)
    assert caught.value.kind == "unknown_profile"


def test_undecodable_bytes_raise():
    with pytest.raises(eikogram_pdf.PdfError, match="cannot parse PDF input") as caught:
        eikogram_pdf.conform(b"not a pdf")
    assert isinstance(caught.value, ValueError)
    assert caught.value.kind == "decode"
