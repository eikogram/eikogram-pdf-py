"""The COS Value model: constructors, accessors, equality and lookups."""

from __future__ import annotations

import pytest

import eikogram_pdf

V = eikogram_pdf.Value


def test_scalar_kinds_and_accessors():
    assert V.from_boolean(True).kind == "boolean"
    assert V.from_boolean(True).boolean is True
    assert V.from_boolean(False).boolean is False
    assert V.from_integer(42).kind == "integer"
    assert V.from_integer(42).integer == 42
    assert V.from_integer(-7).integer == -7
    assert V.from_real(1.5).kind == "real"
    assert V.from_real(1.5).real == 1.5
    assert V.from_null().kind == "null"
    assert V.from_null().boolean is None
    assert V.from_null().integer is None
    assert V.from_null().real is None
    assert V.from_null().name is None
    assert V.from_null().bytes is None
    assert V.from_null().items is None
    assert V.from_null().entries is None
    assert V.from_null().data is None
    assert V.from_null().oid is None
    assert V.from_null().gen is None


def test_name_accepts_str_and_bytes():
    from_str = V.from_name("Type")
    from_bytes = V.from_name(b"Type")
    assert from_str.kind == "name"
    assert from_str.name == b"Type"
    assert from_str == from_bytes


def test_string_flavours():
    literal = V.from_string(b"Hello")
    hexes = V.from_hex_string(b"Hello")
    assert literal.kind == "literal_string"
    assert hexes.kind == "hex_string"
    assert literal.bytes == b"Hello"
    assert hexes.bytes == b"Hello"
    assert literal != hexes
    assert V.from_string("Hello").bytes == b"Hello"
    assert V.from_hex_string("Hello").bytes == b"Hello"


def test_array():
    array = V.from_array([V.from_integer(1), V.from_name("X"), V.from_null()])
    assert array.kind == "array"
    assert [item.kind for item in array.items] == ["integer", "name", "null"]
    assert array.items[0].integer == 1
    assert array.items[1].name == b"X"
    assert array.get("X") is None


def test_dictionary_from_mapping_and_pairs():
    mapping = {
        "Type": V.from_name("Catalog"),
        "Count": V.from_integer(3),
    }
    dictionary = V.from_dictionary(mapping)
    assert dictionary.kind == "dictionary"
    assert [key.name for key, _ in dictionary.entries] == [b"Type", b"Count"]
    assert dictionary.get("Type").name == b"Catalog"
    assert dictionary.get("Count").integer == 3
    assert dictionary.get(b"Type") == V.from_name("Catalog")
    assert dictionary.get("Missing") is None

    pairs = V.from_dictionary(
        [(V.from_name("Type"), V.from_name("Catalog")), (V.from_name("Count"), V.from_integer(3))]
    )
    assert pairs == dictionary


def test_stream():
    stream = V.from_stream({"Length": V.from_integer(3)}, b"q Q")
    assert stream.kind == "stream"
    assert stream.data == b"q Q"
    assert stream.get("Length").integer == 3
    assert [key.name for key, _ in stream.entries] == [b"Length"]
    assert stream.bytes is None


def test_reference():
    reference = V.from_reference(3)
    assert reference.kind == "reference"
    assert reference.oid == 3
    assert reference.gen == 0
    explicit = V.from_reference(3, 1)
    assert explicit.oid == 3 and explicit.gen == 1
    assert reference != explicit


def test_equality():
    assert V.from_integer(1) == V.from_integer(1)
    assert V.from_integer(1) != V.from_integer(2)
    assert V.from_string(b"a") != V.from_hex_string(b"a")
    assert V.from_null() != V.from_boolean(False)
    assert V.from_integer(1) != 1
    assert V.from_integer(1) != None  # noqa: E711


def test_dictionary_get_rejects_non_names():
    dictionary = V.from_dictionary({"A": V.from_integer(1)})
    assert dictionary.get("A").integer == 1


def test_reprs():
    assert repr(V.from_boolean(True)) == "Value(boolean=True)"
    assert repr(V.from_integer(5)) == "Value(integer=5)"
    assert repr(V.from_real(1.5)) == "Value(real=1.5)"
    assert repr(V.from_name("Type")) == "Value(name=b'Type')"
    assert repr(V.from_string(b"hi")) == "Value(literal_string=b'hi')"
    assert repr(V.from_hex_string(b"hi")) == "Value(hex_string=b'hi')"
    assert repr(V.from_null()) == "Value(null)"
    assert repr(V.from_array([V.from_integer(1)])) == "Value(array(len=1))"
    assert repr(V.from_dictionary({"A": V.from_integer(1)})) == "Value(dictionary(len=1))"
    assert repr(V.from_stream({}, b"abc")) == "Value(stream(len=3))"
    assert repr(V.from_reference(2, 0)) == "Value(reference=(2, 0))"


def test_value_is_immutable():
    value = V.from_integer(1)
    with pytest.raises(AttributeError):
        value.integer = 2  # type: ignore[misc]


def test_object_wrapper():
    direct = eikogram_pdf.Object.direct(V.from_integer(4))
    assert direct.value.integer == 4
    assert direct.oid == 0
    assert direct.gen == 0
    assert direct.is_indirect is False
    assert direct.reference() == V.from_reference(0, 0)

    indirect = eikogram_pdf.Object.indirect(V.from_name("Catalog"), 7, 2)
    assert indirect.value.name == b"Catalog"
    assert indirect.oid == 7
    assert indirect.gen == 2
    assert indirect.is_indirect is True
    assert indirect.reference() == V.from_reference(7, 2)
    assert repr(indirect) == "Object(oid=7, gen=2, kind='name')"


def test_object_deref():
    document = eikogram_pdf.Document()
    document.insert(eikogram_pdf.Object.indirect(V.from_integer(10), 1, 0))
    wrapper = eikogram_pdf.Object.direct(V.from_null())
    resolved = wrapper.deref(document, V.from_reference(1))
    assert resolved.integer == 10
    # A direct value passes through unchanged.
    assert wrapper.deref(document, V.from_name("Keep")).name == b"Keep"
    # A dangling reference passes through unchanged.
    assert wrapper.deref(document, V.from_reference(99)).kind == "reference"


def test_encode_decode_name():
    assert eikogram_pdf.encode_name("Type") == b"/Type"
    assert eikogram_pdf.encode_name(b"A B") == b"/A#20B"
    assert eikogram_pdf.encode_name("Web#1") == b"/Web#231"
    assert eikogram_pdf.decode_name(b"/A#20B") == b"A B"
    assert eikogram_pdf.decode_name("A#20B") == b"A B"
    assert eikogram_pdf.decode_name(b"A#zB") == b"A#zB"


def test_text_string():
    pdf_string = eikogram_pdf.text_string("Hi")
    assert pdf_string.kind == "literal_string"
    assert pdf_string.bytes == b"Hi"
    unicode_string = eikogram_pdf.text_string("café")
    assert unicode_string.kind == "hex_string"
    assert unicode_string.bytes.startswith(b"\xfe\xff")
