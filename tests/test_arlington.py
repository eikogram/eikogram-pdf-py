"""The Arlington PDF Model: definitions and the typed layer."""

from __future__ import annotations

from _support import V, minimal_document

import eikogram_pdf


def test_definitions():
    definitions = eikogram_pdf.arlington_definitions()
    assert len(definitions) == 613
    names = definitions.names
    assert len(names) == 613
    assert "PageObject" in names
    assert "PageObject" in definitions
    assert definitions.contains("PageObject")
    assert definitions.contains("NoSuchObject") is False
    assert definitions.get("NoSuchObject") is None
    assert repr(definitions) == "Definitions(len=613)"

    page = definitions.get("PageObject")
    assert page is not None
    assert page.name == "PageObject"
    assert "MediaBox" in page.keys
    assert page.is_map is False
    assert page.has_wildcard is False
    assert repr(page) == 'ObjectDefinition(name="PageObject", fields=34)'

    media_box = page.field("MediaBox")
    assert media_box is not None
    assert media_box.key == "MediaBox"
    assert media_box.types == ["rectangle"]
    assert media_box.types_raw == "rectangle"
    assert media_box.inheritable is True
    assert media_box.always_required is True
    assert media_box.is_predicated is False
    assert media_box.required == "TRUE"
    assert media_box.possible_values is None
    assert page.field("NoSuchField") is None
    assert repr(media_box) == 'FieldDefinition(key="MediaBox")'

    map_definition = definitions.get("ArrayOf3DCrossSection")
    assert map_definition is not None
    assert map_definition.is_map is True
    assert map_definition.has_wildcard is True


def test_object_definition_helpers():
    assert eikogram_pdf.arlington_object_definition("PageObject").name == "PageObject"
    assert eikogram_pdf.arlington_object_definition("NoSuchObject") is None

    tsv = "Key\tType\nFoo\tinteger\nBar\tname\n"
    parsed = eikogram_pdf.arlington_parse_object_definition("Custom", tsv)
    assert parsed.name == "Custom"
    assert parsed.keys == ["Foo", "Bar"]
    assert [field.key for field in parsed.fields] == ["Foo", "Bar"]
    assert parsed.fields[0].types == ["integer"]
    assert parsed.fields[1].types == ["name"]


def test_typed_layer():
    document = minimal_document()
    document.version = "1.7"
    page_value = document.page(0).dict

    definition = eikogram_pdf.arlington_classify(page_value)
    assert definition is not None
    assert definition.name == "PageObject"
    assert eikogram_pdf.arlington_classify(V.from_integer(1)) is None

    typed = eikogram_pdf.arlington_typed(document, page_value)
    assert typed is not None
    assert typed.type_name == "PageObject"
    assert typed.definition.name == "PageObject"
    assert typed.value == page_value
    assert typed.version == eikogram_pdf.PdfVersion(1, 7)
    assert str(typed.version) == "1.7"
    assert repr(typed) == 'TypedObject(type_name="PageObject")'

    field_definition = typed.field_definition("MediaBox")
    assert field_definition is not None
    assert field_definition.key == "MediaBox"

    raw = typed.raw("MediaBox")
    assert raw is not None
    assert raw.kind == "array"
    assert typed.raw("NoSuchField") is None

    value = typed.get("Type")
    assert value is not None
    assert value.kind == "name"
    assert value.value == "Page"
    assert typed.get("NoSuchField") is None

    media_box = typed.get("MediaBox")
    assert media_box is not None
    assert media_box.kind == "rectangle"
    assert media_box.value == [0.0, 0.0, 612.0, 792.0]

    assert set(typed.allowed_values("Type")) == {"Page", "Template"}

    findings = typed.validate()
    assert findings == []

    rotated = minimal_document()
    page_dict = rotated.page(0).dict
    # Force an invalid /Rotate value through the object table.
    bad_value = V.from_dictionary(
        {
            "Type": V.from_name("Page"),
            "Rotate": V.from_string(b"sideways"),
        }
    )
    assert eikogram_pdf.arlington_classify(bad_value) is not None
    assert eikogram_pdf.arlington_typed(rotated, bad_value) is not None
    assert eikogram_pdf.arlington_typed(rotated, V.from_integer(1)) is None
    assert page_dict.get("Type").name == b"Page"


def test_coverage():
    coverage = eikogram_pdf.arlington_coverage()
    assert coverage.total == 613
    assert len(coverage.covered) + len(coverage.not_applicable) + len(coverage.gap) == 613
    assert "PageObject" in coverage.covered
    assert repr(coverage).startswith("Coverage(covered=")


def test_pdf_version():
    version = eikogram_pdf.PdfVersion(1, 7)
    assert version.major == 1
    assert version.minor == 7
    assert str(version) == "1.7"
    assert repr(version) == "PdfVersion(1.7)"
    assert version == eikogram_pdf.PdfVersion.parse("1.7")
    assert eikogram_pdf.PdfVersion.parse("not-a-version") is None
    assert eikogram_pdf.PdfVersion.latest() == eikogram_pdf.PdfVersion(2, 0)
    assert eikogram_pdf.PdfVersion.from_tsv_cell("fn:SinceVersion(2.0)") == eikogram_pdf.PdfVersion(2, 0)
    assert eikogram_pdf.PdfVersion.from_tsv_cell("1.4") == eikogram_pdf.PdfVersion(1, 4)
    assert eikogram_pdf.PdfVersion.from_tsv_cell("") is None
