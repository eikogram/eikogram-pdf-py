"""Navigation: destinations, links, outline, page labels and tab order."""

from __future__ import annotations

import pytest

from _support import V, two_page_document

import eikogram_pdf


def test_fit_and_destination():
    fit = eikogram_pdf.Fit.fit()
    assert fit.kind == "fit"
    assert fit.left is None and fit.top is None and fit.zoom is None

    xyz = eikogram_pdf.Fit.xyz(left=10.0, zoom=2.0)
    assert xyz.kind == "xyz"
    assert xyz.left == 10.0
    assert xyz.top is None
    assert xyz.zoom == 2.0

    area = eikogram_pdf.Fit.fit_r(0.0, 1.0, 10.0, 20.0)
    assert area.kind == "fit_r"
    assert (area.left, area.bottom, area.right, area.top) == (0.0, 1.0, 10.0, 20.0)
    assert eikogram_pdf.Fit.fit_h(5.0).top == 5.0
    assert eikogram_pdf.Fit.fit_v(5.0).left == 5.0
    assert eikogram_pdf.Fit.fit_b().kind == "fit_b"
    assert eikogram_pdf.Fit.fit_bh(1.0).top == 1.0
    assert eikogram_pdf.Fit.fit_bv(1.0).left == 1.0
    assert xyz == eikogram_pdf.Fit.xyz(10.0, None, 2.0)
    assert xyz != fit

    destination = eikogram_pdf.Destination(1)
    assert destination.page == 1
    assert destination.fit == eikogram_pdf.Fit.fit()
    assert repr(destination) == "Destination(page=1, fit='fit')"

    assert eikogram_pdf.Destination(0, fit).fit == fit
    assert eikogram_pdf.Destination.fit_h(0, 10.0).fit.kind == "fit_h"
    assert eikogram_pdf.Destination.fit_v(0).fit.kind == "fit_v"
    xyz_destination = eikogram_pdf.Destination.xyz(0, 1.0, 2.0, 3.0)
    assert xyz_destination.fit.kind == "xyz"
    assert xyz_destination.array(V.from_reference(3)).kind == "array"
    document = two_page_document()
    assert destination.to_value(document).items[0] == V.from_reference(4)
    assert eikogram_pdf.Destination(99).to_value(document) is None


def test_link_targets():
    destination_target = eikogram_pdf.LinkTarget.from_destination(
        eikogram_pdf.Destination(0)
    )
    assert destination_target.kind == "destination"
    assert destination_target.destination.page == 0
    assert destination_target.name is None
    assert destination_target.uri is None

    named = eikogram_pdf.LinkTarget.from_named(b"chapter-one")
    assert named.kind == "named_destination"
    assert named.name == b"chapter-one"
    assert eikogram_pdf.LinkTarget.from_named("chapter-one").name == b"chapter-one"

    uri = eikogram_pdf.LinkTarget.from_uri("https://example.org/")
    assert uri.kind == "uri"
    assert uri.uri == "https://example.org/"


def test_link_annotations_and_navigation_round_trip():
    document = two_page_document()
    document.set_named_destinations({"chapter-one": eikogram_pdf.Destination(0)})

    link = eikogram_pdf.LinkAnnotation(
        [50.0, 700.0, 200.0, 720.0],
        eikogram_pdf.LinkTarget.from_uri("https://example.org/"),
        contents="Example",
        border=[0.0, 0.0, 1.0],
        highlight="invert",
    )
    assert link.rect == [50.0, 700.0, 200.0, 720.0]
    assert link.contents == "Example"
    assert link.border == [0.0, 0.0, 1.0]
    assert link.highlight == "invert"
    assert link.target.kind == "uri"
    annotation_oid = document.add_link_annotation(0, link)
    assert annotation_oid > 0

    document.set_page_tab_order(0, "row")
    outline_oid = document.set_outline(
        [
            eikogram_pdf.OutlineItem(
                "Chapter 1",
                target=eikogram_pdf.LinkTarget.from_destination(
                    eikogram_pdf.Destination(0)
                ),
            ),
            eikogram_pdf.OutlineItem(
                "Chapter 2", children=[eikogram_pdf.OutlineItem("Section 2.1")]
            ),
        ]
    )
    assert outline_oid is not None
    document.set_page_labels(
        [
            eikogram_pdf.PageLabelRange(0, "roman_lower"),
            eikogram_pdf.PageLabelRange(2, "decimal", "A-", 1),
        ]
    )

    parsed = eikogram_pdf.parse(eikogram_pdf.write(document))

    page = parsed.page(0)
    assert page.dict.get("Tabs").name == b"R"
    annots = page.dict.get("Annots").items
    assert annots[0] == V.from_reference(annotation_oid)
    annotation = parsed.object(annotation_oid).value
    assert annotation.get("Type").name == b"Annot"
    assert annotation.get("Subtype").name == b"Link"
    rect_values = [
        value.integer if value.integer is not None else value.real
        for value in annotation.get("Rect").items
    ]
    assert rect_values == [50, 700, 200, 720]
    assert annotation.get("H").name == b"I"
    assert annotation.get("Contents").bytes == b"Example"
    assert annotation.get("A").get("S").name == b"URI"
    assert annotation.get("A").get("URI").bytes == b"https://example.org/"

    catalog = parsed.catalog()
    assert catalog.get("Outlines") == V.from_reference(outline_oid)
    outlines = parsed.object(outline_oid).value
    assert outlines.get("Type").name == b"Outlines"
    assert outlines.get("Count").integer == 3
    first = parsed.object(outlines.get("First").oid).value
    assert first.get("Title").bytes == b"Chapter 1"
    assert first.get("Dest").kind == "array"

    labels = catalog.get("PageLabels")
    assert labels.kind == "dictionary"
    nums = labels.get("Nums").items
    assert nums[0].integer == 0
    assert nums[1].get("S").name == b"r"
    assert nums[2].integer == 2
    assert nums[3].get("S").name == b"D"
    assert nums[3].get("P").bytes == b"A-"
    assert nums[3].get("St").integer == 1

    names = catalog.get("Names").get("Dests")
    assert names.kind == "reference"


def test_named_destinations_returns_none_when_empty():
    document = two_page_document()
    assert document.set_named_destinations({}) is None
    assert document.set_outline([]) is None


def test_invalid_navigation_values():
    document = two_page_document()
    with pytest.raises(eikogram_pdf.PdfError):
        document.set_page_tab_order(0, "diagonal")
    with pytest.raises(eikogram_pdf.PdfError):
        eikogram_pdf.LinkAnnotation(
            [0.0, 0.0, 1.0, 1.0],
            eikogram_pdf.LinkTarget.from_uri("https://example.org/"),
            highlight="glow",
        )
    with pytest.raises(eikogram_pdf.PdfError):
        eikogram_pdf.PageLabelRange(0, "binary")
    with pytest.raises(eikogram_pdf.PdfError):
        document.set_page_labels([eikogram_pdf.PageLabelRange(1, "decimal")])
