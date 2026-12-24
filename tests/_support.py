"""Shared helpers for the eikogram_pdf tests (not a test module)."""

from __future__ import annotations

import eikogram_pdf

V = eikogram_pdf.Value


def minimal_document(
    pages: int = 1,
    content: bytes | None = b"0 0 100 100 re f",
) -> eikogram_pdf.Document:
    """A minimal document: catalog, page tree, pages and content streams."""
    document = eikogram_pdf.Document()
    document.insert(
        eikogram_pdf.Object.indirect(
            V.from_dictionary(
                {
                    "Type": V.from_name("Catalog"),
                    "Pages": V.from_reference(2),
                }
            ),
            1,
            0,
        )
    )
    kids = [V.from_reference(3 + index) for index in range(pages)]
    document.insert(
        eikogram_pdf.Object.indirect(
            V.from_dictionary(
                {
                    "Type": V.from_name("Pages"),
                    "Kids": V.from_array(kids),
                    "Count": V.from_integer(pages),
                }
            ),
            2,
            0,
        )
    )
    for index in range(pages):
        page_oid = 3 + index
        page_entries: dict[str, eikogram_pdf.Value] = {
            "Type": V.from_name("Page"),
            "Parent": V.from_reference(2),
            "MediaBox": V.from_array(
                [
                    V.from_integer(0),
                    V.from_integer(0),
                    V.from_integer(612),
                    V.from_integer(792),
                ]
            ),
            "Resources": V.from_dictionary({}),
        }
        if content is not None:
            content_oid = 3 + pages + index
            page_entries["Contents"] = V.from_reference(content_oid)
            document.insert(
                eikogram_pdf.Object.indirect(
                    V.from_stream({}, content),
                    content_oid,
                    0,
                )
            )
        document.insert(
            eikogram_pdf.Object.indirect(V.from_dictionary(page_entries), page_oid, 0)
        )
    document.trailer = V.from_dictionary({"Root": V.from_reference(1)})
    return document


def two_page_document(content: bytes | None = b"0 0 100 100 re f") -> eikogram_pdf.Document:
    return minimal_document(pages=2, content=content)
