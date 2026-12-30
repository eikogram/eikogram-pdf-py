"""Module surface: version, exports, exceptions and constants."""

from __future__ import annotations

import eikogram_pdf

EXPECTED_EXPORTS = {
    "ARLINGTON_MODEL_VERSION",
    "Coverage",
    "Conformance",
    "Definitions",
    "Destination",
    "Diagnostic",
    "Document",
    "DocumentInfo",
    "Drawing",
    "EmbeddedFont",
    "EncryptionOptions",
    "FieldDefinition",
    "Finding",
    "Fit",
    "InlineImage",
    "Linearization",
    "LinkAnnotation",
    "LinkTarget",
    "LossEntry",
    "LossReport",
    "LoweredDocument",
    "MATHML_NAMESPACE",
    "Object",
    "ObjectDefinition",
    "Operation",
    "OutlineItem",
    "PDF2_NAMESPACE",
    "Page",
    "PageLabelRange",
    "Parser",
    "PdfError",
    "PdfVersion",
    "ProjectedDrawing",
    "ProjectionError",
    "Report",
    "Source",
    "StructureChild",
    "StructureElement",
    "Token",
    "Tokenizer",
    "TrueTypeFont",
    "TypedObject",
    "TypedValue",
    "Value",
    "ViewerPreferences",
    "XrefEntry",
    "XrefSection",
    "arlington_classify",
    "arlington_coverage",
    "arlington_definitions",
    "arlington_object_definition",
    "arlington_parse_object_definition",
    "arlington_typed",
    "artifact",
    "conform",
    "conforms",
    "decode_name",
    "decode_stream",
    "document_to_drawing",
    "drawing_to_document",
    "encode_name",
    "marked_content",
    "page_to_drawing",
    "parse",
    "parse_content",
    "parse_recovering",
    "parse_with_password",
    "serialize",
    "serialize_indirect",
    "text_string",
    "to_bytes",
    "validate",
    "write",
    "write_conforming",
    "write_encrypted",
    "write_incremental",
    "write_linearized",
    "write_pdfa4",
    "write_pdfua2",
    "write_wtpdf",
    "__version__",
}


def test_module_surface():
    assert eikogram_pdf.__version__ == "0.1.1"
    assert set(eikogram_pdf.__all__) == EXPECTED_EXPORTS
    for name in eikogram_pdf.__all__:
        assert hasattr(eikogram_pdf, name), name


def test_exceptions_are_value_errors():
    assert issubclass(eikogram_pdf.PdfError, ValueError)
    assert issubclass(eikogram_pdf.ProjectionError, ValueError)
    assert eikogram_pdf.PdfError is not eikogram_pdf.ProjectionError


def test_namespace_constants():
    assert eikogram_pdf.PDF2_NAMESPACE == "http://iso.org/pdf2/ssn"
    assert eikogram_pdf.MATHML_NAMESPACE == "http://www.w3.org/1998/Math/MathML"
    assert eikogram_pdf.ARLINGTON_MODEL_VERSION == "latest"


def test_docstrings_exist():
    assert eikogram_pdf.__doc__
    for name in ("parse", "write", "Value", "Document", "Page", "parse_content"):
        assert getattr(eikogram_pdf, name).__doc__
