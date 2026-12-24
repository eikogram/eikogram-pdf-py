"""Tagged structure: StructureElement, StructureChild, set_structure_tree."""

from __future__ import annotations

from _support import V, minimal_document

import eikogram_pdf


def test_structure_element_builder():
    leaf = eikogram_pdf.StructureElement("P").with_mcid(0)
    assert leaf.role == "P"
    assert leaf.is_mathml is False
    assert leaf.page is None
    assert len(leaf.children) == 1
    child = leaf.children[0]
    assert child.kind == "mcid"
    assert child.mcid == 0
    assert child.element is None
    assert child.annotation_oid is None

    root = (
        eikogram_pdf.StructureElement("Document")
        .with_page(0)
        .with_child(
            eikogram_pdf.StructureElement("H1").with_mcid(0).with_alt("The heading")
        )
        .with_child(leaf)
        .with_lang("en")
        .with_class("lead")
    )
    assert root.page == 0
    assert len(root.children) == 2
    heading = root.children[0].element
    assert heading is not None
    assert heading.role == "H1"
    assert heading.alt == "The heading"
    assert root.lang == "en"
    assert root.classes == ["lead"]
    assert repr(heading) == 'StructureElement(role="H1", mathml=False, children=1)'


def test_structure_element_mathml():
    math = eikogram_pdf.StructureElement.mathml("math")
    assert math.is_mathml is True
    assert math.role == "math"
    assert math.with_ref(1).refs == [1]
    annotated = math.with_annotation(7)
    assert annotated.children[0].kind == "annotation"
    assert annotated.children[0].annotation_oid == 7
    attributed = math.with_attributes(V.from_dictionary({"O": V.from_name("Layout")}))
    assert attributed.attributes.get("O").name == b"Layout"


def test_set_structure_tree_round_trip():
    root = (
        eikogram_pdf.StructureElement("Document")
        .with_page(0)
        .with_child(
            eikogram_pdf.StructureElement("H1").with_mcid(0).with_alt("The heading")
        )
        .with_child(eikogram_pdf.StructureElement("P").with_mcid(1))
        .with_child(
            eikogram_pdf.StructureElement("Formula").with_child(
                eikogram_pdf.StructureElement.mathml("math").with_child(
                    eikogram_pdf.StructureElement.mathml("mrow").with_mcid(2)
                )
            )
        )
    )
    document = minimal_document()
    tree_oid = document.set_structure_tree(root)
    assert tree_oid > 0

    parsed = eikogram_pdf.parse(eikogram_pdf.write(document))
    catalog = parsed.catalog()
    assert catalog.get("StructTreeRoot") == V.from_reference(tree_oid)
    assert catalog.get("MarkInfo").get("Marked").boolean is True
    tree = parsed.object(tree_oid).value
    assert tree.get("Type").name == b"StructTreeRoot"
    assert tree.get("ParentTree").kind == "dictionary"
    # The page carries its /StructParents key.
    assert parsed.page(0).dict.get("StructParents") is not None


def test_set_role_and_class_maps():
    root = eikogram_pdf.StructureElement("Document").with_page(0).with_mcid(0)
    document = minimal_document()
    tree_oid = document.set_structure_tree(root)
    document.set_role_map(tree_oid, {"MyHeading": "H1"})
    document.set_class_map(
        tree_oid, {"lead": V.from_dictionary({"O": V.from_name("Layout")})}
    )
    parsed = eikogram_pdf.parse(eikogram_pdf.write(document))
    tree = parsed.object(tree_oid).value
    assert tree.get("RoleMap").get("MyHeading").name == b"H1"
    assert tree.get("ClassMap").get("lead").get("O").name == b"Layout"

    # Pairs work as well as mappings.
    document.set_role_map(tree_oid, [("Other", "P")])
    reparsed = eikogram_pdf.parse(eikogram_pdf.write(document))
    assert (
        reparsed.object(tree_oid).value.get("RoleMap").get("Other").name == b"P"
    )


def test_marked_content_and_artifact():
    assert (
        eikogram_pdf.marked_content("H1", 0, "40 700 200 20 re f")
        == "/H1 <</MCID 0>> BDC\n40 700 200 20 re f\nEMC\n"
    )
    assert eikogram_pdf.artifact("x") == "/Artifact BMC\nx\nEMC\n"
