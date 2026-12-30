# eikogram-pdf (Python)

Python bindings for the Eikogram PDF document model — a clean-room
ISO 32000-2 PDF engine built with
[PyO3](https://github.com/PyO3/pyo3) + [maturin](https://github.com/PyO3/maturin):
a COS object model, page tree and content-stream parser, a deterministic
writer (plain, AES-256 encrypted, PDF/A-4 / PDF/UA-2 / WTPDF conforming,
incremental and linearized), font embedding, tagged structure and
navigation builders, the Arlington PDF Model, and the projection to the
format-neutral Eikogram Drawing Model.

The engine lives in [`eikogram/eikogram-pdf`](https://github.com/eikogram/eikogram-pdf)
(crate `eikogram-pdf`, published on crates.io) and lands here as a Cargo
dependency; this repository owns only the Python surface and the packaging.
The same crate backs the Ruby bindings (`eikogram/eikogram-pdf-ruby`).

## Install

```sh
pip install eikogram-pdf
```

## Reading a PDF

```python
import eikogram_pdf

document = eikogram_pdf.parse(data)          # bytes or str
document.version                             # "1.7" (the %PDF header version)
document.linearization                       # Linearization or None
document.xref                                # XrefSection or None
len(document)                                # number of indirect objects
document.trailer                             # Value (dictionary) or None
document.catalog()                           # the /Root dictionary (Value) or None
document.object(1, 0)                        # Object(oid=1, gen=0, ...) or None
document.object(1)                           # generation 0 accepts any generation

pages = document.pages()                     # list[Page], in document order
page = document.page(0)                      # Page or None
page.index                                   # 0
page.oid                                     # object number (or None)
page.media_box                               # [0.0, 0.0, 612.0, 792.0] or None
page.crop_box                                # [llx, lly, urx, ury] or None
page.rotate                                  # 0 (degrees, inherited)
page.resources                               # Value or None
page.dict                                    # the page dictionary (Value)
page.content_streams()                       # list[Value] (streams, resolved)
raw = page.content_bytes()                   # filter-decoded content bytes
page.font(b"F1")                             # /Resources /Font /F1 (Value or None)
page.xobject("Im1")                          # str or bytes accepted as names
page.color_space("CS0")
page.ext_gstate("GS0")
page.resource("Font", "F1")                  # any resource category
```

`parse_with_password(data, password)` opens encrypted documents (RC4-40,
RC4-128, AES-128, AES-256) and `parse_recovering(data)` falls back to a
scan-based cross-reference rebuild when the strict reader rejects a file.

## COS values

`Value` wraps the PDF object syntax: booleans, integers, reals, names,
literal and hexadecimal strings, null, arrays, dictionaries, streams and
indirect references. Values are immutable and compare by value.

```python
from eikogram_pdf import Value

number = Value.from_integer(42)
name = Value.from_name("Type")               # str or bytes; decode to raw bytes
text = Value.from_string(b"Hello")           # literal string (...)
hexes = Value.from_hex_string(b"48656c6c6f")  # hex string <...>
real = Value.from_real(1.5)
flag = Value.from_boolean(True)
nothing = Value.from_null()
array = Value.from_array([Value.from_integer(1), name])
dictionary = Value.from_dictionary({"Type": Value.from_name("Catalog"), "Count": number})
stream = Value.from_stream({"Length": Value.from_integer(3)}, b"q Q")
reference = Value.from_reference(3, 0)       # or Value.from_reference(3)

real.kind          # "real"
number.integer     # 42
number.boolean     # None — accessors answer only for their kind
name.name          # b"Type"
text.bytes         # b"Hello" (payload of either string flavour)
array.items        # [Value(integer=1), Value(name=b'Type')]
dictionary.entries # [(Value(name=b'Type'), Value(name=b'Catalog')), ...]
stream.data        # b"q Q"
reference.oid      # 3
reference.gen      # 0
dictionary.get("Type")   # Value(name=b'Catalog')
```

`kind` is one of `"boolean"`, `"integer"`, `"real"`, `"name"`,
`"literal_string"`, `"hex_string"`, `"null"`, `"array"`, `"dictionary"`,
`"stream"`, `"reference"`.

`Object` adds the object number and generation:

```python
obj = eikogram_pdf.Object.indirect(Value.from_integer(5), 4, 0)
obj.value, obj.oid, obj.gen      # Value(integer=5), 4, 0
obj.is_indirect                  # True
obj.reference()                  # Value(reference=(4, 0))
obj.deref(document, reference)   # resolve a reference through a document

blank = eikogram_pdf.Document()
blank.insert(eikogram_pdf.Object.indirect(Value.from_integer(5), 1, 0))
```

## Building and writing a document

```python
V = eikogram_pdf.Value

doc = eikogram_pdf.Document()
doc.version = "1.7"
doc.insert(eikogram_pdf.Object.indirect(
    V.from_dictionary({"Type": V.from_name("Catalog"), "Pages": V.from_reference(2)}), 1, 0))
doc.insert(eikogram_pdf.Object.indirect(
    V.from_dictionary({"Type": V.from_name("Pages"),
                       "Kids": V.from_array([V.from_reference(3)]),
                       "Count": V.from_integer(1)}), 2, 0))
doc.insert(eikogram_pdf.Object.indirect(
    V.from_dictionary({"Type": V.from_name("Page"),
                       "Parent": V.from_reference(2),
                       "MediaBox": V.from_array([V.from_integer(0), V.from_integer(0),
                                                 V.from_integer(612), V.from_integer(792)])}), 3, 0))
doc.trailer = V.from_dictionary({"Root": V.from_reference(1)})

data = eikogram_pdf.write(doc)       # deterministic PDF bytes
```

Every writer entry point takes a `Document` and returns `bytes`:

| Function | Description |
|---|---|
| `write(document)` | Deterministic serialization (xref stream for 1.5+, classic table before) |
| `write_encrypted(document, options)` | PDF 2.0 AES-256 (V 5, R 6) encrypted file |
| `write_conforming(document, conformance)` | PDF 2.0 declaring the given conformance |
| `write_pdfa4(document, level="basic")` | PDF/A-4 (`"basic"`, `"engineering"`, `"file_attachments"`) |
| `write_pdfua2(document)` | PDF/UA-2 |
| `write_wtpdf(document, level)` | WTPDF 1.0 (`"reuse"`, `"accessibility"`) |
| `write_incremental(original, document)` | Incremental update appended to the original bytes |
| `write_linearized(document)` | Linearized file |
| `serialize(value)` | One COS value as canonical bytes |
| `serialize_indirect(object)` | One indirect object (`oid gen obj ... endobj`) |
| `to_bytes(document)` | Assemble file bytes back from a parsed document |

```python
options = eikogram_pdf.EncryptionOptions(user_password="secret", owner_password="owner")
blob = eikogram_pdf.write_encrypted(doc, options)
reopened = eikogram_pdf.parse_with_password(blob, "secret")

conformance = eikogram_pdf.Conformance(pdfa4="basic", pdfua2=True, lang="en")
blob = eikogram_pdf.write_conforming(doc, conformance)
```

`Conformance(pdfa4=None, pdfua2=False, wtpdf=None, lang="en")` fields are
also readable and writable attributes. `EncryptionOptions(user_password=b"",
owner_password=b"", permissions=-4, encrypt_metadata=True)` takes `bytes` or
`str` passwords.

## Content streams

```python
items = eikogram_pdf.parse_content(b"1 0 0 1 10 20 cm /F1 12 Tf (Hi) Tj")
for item in items:
    if item.kind == "operator":         # an Operation
        item.operator                   # b"Tj"
        item.operands                   # list[Value]
        item.position                   # byte offset in the stream
    else:                               # an InlineImage
        item.header                     # list[tuple[bytes, Value]] (expanded keys)
        item.data                       # raw payload bytes
```

`parse_content` returns `Operation` and `InlineImage` objects (the two
variants of the crate's `ContentItem`). `decode_stream(dict, data)` decodes
a stream payload through its filter pipeline.

## Metadata

```python
doc.set_info(eikogram_pdf.DocumentInfo(title="Manual", author="Ribose",
                                        keywords="pdf", trapped="false"))
doc.set_viewer_preferences(eikogram_pdf.ViewerPreferences(
    hide_toolbar=True, display_doc_title=True, non_full_screen_page_mode="use_outlines"))
doc.set_page_mode("use_outlines")
doc.set_page_layout("single_page")
```

`DocumentInfo` fields: `title`, `author`, `subject`, `keywords`, `creator`,
`producer`, `creation_date`, `mod_date`, `trapped` (`"true"`, `"false"`,
`"unknown"`). `ViewerPreferences` fields: `hide_toolbar`, `hide_menubar`,
`hide_window_ui`, `fit_window`, `center_window`, `display_doc_title`,
`non_full_screen_page_mode`, `direction` (`"left_to_right"`,
`"right_to_left"`), `print_scaling` (`"app_default"`, `"none"`), `duplex`
(`"simplex"`, `"duplex_flip_short_edge"`, `"duplex_flip_long_edge"`),
`pick_tray_by_pdf_size`, `print_page_range`, `num_copies`; `to_value()`
returns the dictionary as a `Value`.

`set_page_mode` accepts `"use_none"`, `"use_outlines"`, `"use_thumbs"`,
`"full_screen"`, `"use_oc"`, `"use_attachments"`. `set_page_layout` accepts
`"single_page"`, `"one_column"`, `"two_column_left"`, `"two_column_right"`,
`"two_page_left"`, `"two_page_right"`.

## Tagged structure

```python
from eikogram_pdf import StructureElement, marked_content

root = (
    StructureElement("Document")
    .with_page(0)
    .with_child(StructureElement("H1").with_mcid(0).with_alt("The heading"))
    .with_child(StructureElement("P").with_mcid(1))
)
tree_oid = doc.set_structure_tree(root)
doc.set_role_map(tree_oid, {"MyHeading": "H1"})
doc.set_class_map(tree_oid, {"lead": Value.from_dictionary({"O": Value.from_name("Layout")})})
```

`StructureElement(role)` creates a PDF 2.0 standard-structure element;
`StructureElement.mathml(role)` a MathML 3.0 element. The `with_*` methods
(`with_page`, `with_mcid`, `with_child`, `with_annotation`, `with_ref`,
`with_alt`, `with_actual_text`, `with_lang`, `with_class`,
`with_attributes`) return a new element. Read-only properties: `role`,
`is_mathml`, `page`, `children` (list of `StructureChild`), `refs`, `alt`,
`actual_text`, `lang`, `classes`, `attributes`.

`marked_content(tag, mcid, content)` and `artifact(content)` build
content-stream fragments.

## Navigation

```python
from eikogram_pdf import (Destination, Fit, LinkAnnotation, LinkTarget,
                          OutlineItem, PageLabelRange)

doc.set_named_destinations({"chapter-one": Destination(0)})
doc.add_link_annotation(0, LinkAnnotation(
    [50.0, 700.0, 200.0, 720.0], LinkTarget.from_uri("https://example.org/"),
    contents="Example", highlight="invert"))
doc.set_page_tab_order(0, "row")
doc.set_outline([
    OutlineItem("Chapter 1", target=LinkTarget.from_destination(Destination(0))),
    OutlineItem("Chapter 2", children=[OutlineItem("Section 2.1")]),
])
doc.set_page_labels([PageLabelRange(0, "roman_lower"), PageLabelRange(2, "decimal", "A-", 1)])
```

`Destination(page, fit=None)`; `Destination.fit_h(page, top=None)`,
`Destination.fit_v(page, left=None)`, `Destination.xyz(page, left=None,
top=None, zoom=None)`; `to_value(document)` and `array(page_ref)` expose
the array form. `Fit` has the constructors `Fit.fit()`, `Fit.fit_h(top)`,
`Fit.fit_v(left)`, `Fit.fit_r(left, bottom, right, top)`, `Fit.fit_b()`,
`Fit.fit_bh(top)`, `Fit.fit_bv(left)` and `Fit.xyz(left, top, zoom)` with
`kind`, `left`, `top`, `zoom`, `bottom`, `right` properties.

`LinkTarget.from_destination(destination)`, `LinkTarget.from_named(name)`,
`LinkTarget.from_uri(uri)`. Tab orders: `"row"`, `"column"`, `"structure"`,
`"array"`, `"widget"`. Page-label styles: `"decimal"`, `"roman_upper"`,
`"roman_lower"`, `"letters_upper"`, `"letters_lower"`, `"prefix_only"`.

## Fonts

```python
font = eikogram_pdf.TrueTypeFont.parse(font_bytes)
font.outline             # "true_type" or "cff"
font.is_cff
font.units_per_em
font.num_glyphs
font.postscript_name
font.glyph_id("A")       # glyph id or None (a one-char str or an int code point)
font.advance_width(gid)
font.advance_height(gid) # None when the font has no vertical metrics
font.vertical_origin(gid)
font.glyph_data(gid)
subset_bytes = font.subset({gid_a, gid_b})   # any iterable of glyph ids

embedded = doc.embed_true_type_font(page=0, resource_name="F1",
                                     font_data=font_bytes, text="AB")
embedded2 = doc.embed_font_face(0, "F2", collection_bytes, 1, "AB")
embedded.font_oid, embedded.tag, embedded.encoded, embedded.glyphs
embedded.hex()           # "<00010002>"
```

## Conformance validation

```python
diagnostics = eikogram_pdf.validate(doc, "pdfa4")   # list[Diagnostic]
eikogram_pdf.conforms(doc, "wtpdf")                 # bool
for diagnostic in diagnostics:
    diagnostic.code        # "PDFA4-004"
    diagnostic.severity    # "error" or "warning"
    diagnostic.message
```

Profiles: `"pdfa4"`, `"pdfua2"`, `"wtpdf"`.

## Conformance report lens (`conform`)

`conform(input, profile=None)` runs the conformance lens and returns a
diagnostics-v1 `Report`: pass raw PDF bytes (`bytes`/`bytearray`) or a
parsed `Document`. The profile is an argument name (`"pdfa4"`, `"pdfua2"`,
`"wtpdf"`) or a report id (`"pdf-a-4"`, `"pdf-ua-2"`, `"wtpdf-1-0"`);
`None` (or `"structural"`) runs the default structural lens, which only
requires that the input parse and claims no conformance profile.

```python
report = eikogram_pdf.conform(data)                  # structural lens
report = eikogram_pdf.conform(document, "pdfa4")
report = eikogram_pdf.conform(data, "pdf-a-4")       # same profile by report id
report.valid                  # bool: did the input conform?
report.producer_name          # "eikogram-pdf"
report.producer_version       # the eikogram-pdf engine crate version
report.profile_id             # "structural", "pdf-a-4", "pdf-ua-2" or "wtpdf-1-0"
report.errors                 # summary counts
report.warnings
report.infos
report.to_json()              # canonical diagnostics-v1 JSON (schema_version 1)
report.to_dict()              # the same report as a Python dict
```

Each diagnostic in `to_dict()["diagnostics"]` carries the rule code as
`kind`, its requirement id as `requirement_id` (`pdf.<code>`, e.g.
`pdf.PDFA4-004`), the standard as `citations`, and the rule id in
`context`. An unknown profile or an unparseable input raises `PdfError`
(a `ValueError`) with `kind` `"unknown_profile"` or `"decode"`.

## Eikogram drawing projection

```python
projected = eikogram_pdf.page_to_drawing(page)       # ProjectedDrawing
projected = eikogram_pdf.document_to_drawing(doc)    # first page
drawing = projected.drawing                          # Drawing
drawing.width, drawing.height                        # canvas size
drawing.item_count, drawing.item_kinds               # display-list summary
projected.loss.is_faithful                           # bool
projected.loss.entries                               # list[LossEntry]

lowered = eikogram_pdf.drawing_to_document(drawing)  # LoweredDocument
lowered.document                                     # Document
lowered.loss
```

A projection that cannot run at all raises `ProjectionError` (a
`ValueError`) whose `losses` attribute is the list of `LossEntry`. A lossy
projection that still produces a drawing answers with a `ProjectedDrawing`
whose `loss` lists the losses. `LossReport(entries)`, `LossReport.loss(code,
detail)`, `LossReport.push(code, detail)` and `LossReport.merge(other)`
build reports.

## Arlington PDF Model

```python
definitions = eikogram_pdf.arlington_definitions()
len(definitions)                                  # 613
"PageObject" in definitions
page_definition = definitions.get("PageObject")   # ObjectDefinition
page_definition.name, page_definition.keys
page_definition.is_map, page_definition.has_wildcard
field = page_definition.field("MediaBox")         # FieldDefinition
field.key, field.types, field.possible_values
field.always_required, field.is_predicated, field.inheritable

eikogram_pdf.arlington_object_definition("PageObject")
eikogram_pdf.arlington_parse_object_definition("Custom", tsv_text)
eikogram_pdf.ARLINGTON_MODEL_VERSION              # "latest"
```

The typed layer:

```python
value = page.dict
definition = eikogram_pdf.arlington_classify(value)      # ObjectDefinition or None
typed = eikogram_pdf.arlington_typed(document, value)    # TypedObject or None
typed.type_name                                          # "PageObject"
typed.version                                            # PdfVersion(major=1, minor=7)
typed.get("Rotate")                                      # TypedValue (or None)
typed.raw("MediaBox")                                    # Value or None
typed.allowed_values("Type")                             # list[str]
typed.validate()                                         # list[Finding]
eikogram_pdf.arlington_coverage()                        # Coverage
```

`TypedValue` has `kind` (`"null"`, `"boolean"`, `"integer"`, `"number"`,
`"bitmask"`, `"name"`, `"text"`, `"ascii"`, `"bytes"`, `"date"`,
`"rectangle"`, `"matrix"`, `"array"`, `"dictionary"`, `"stream"`,
`"other"`) and `value` (the Python-native payload). `PdfVersion(major,
minor)` adds `PdfVersion.parse("1.7")`, `PdfVersion.from_tsv_cell(cell)` and
`PdfVersion.latest()`.

## Tokenizer and parser

```python
tokenizer = eikogram_pdf.Tokenizer(data)
token = tokenizer.peek()             # Token or None (does not consume)
token = tokenizer.next_token()       # Token or None
token.kind                           # "integer", "name", "keyword", ...
token.position                       # byte offset
token.value                          # int, float, bytes or None
tokenizer.pos                        # current byte position

parser = eikogram_pdf.Parser(b"<< /Type /Catalog >>")
value = parser.parse_value()         # Value or None
parser.parse_indirect_object()       # (oid, gen, Value) or None
parser.tokenizer_position()

eikogram_pdf.encode_name("A B")      # b"/A#20B"
eikogram_pdf.decode_name(b"/A#20B")  # b"A B"
eikogram_pdf.text_string("Hi")       # Value (PDF text string)
eikogram_pdf.Source.parse(data)      # same as eikogram_pdf.parse(data)
```

## Errors

Every failure from the reader, writer or model raises
`eikogram_pdf.PdfError`, a subclass of `ValueError`:

```python
try:
    eikogram_pdf.parse(b"not a pdf")
except eikogram_pdf.PdfError as exc:
    exc.kind         # "lex", "syntax", "malformed_pdf", "serialize", "filter",
                     # "encryption", "unsupported_version", "object_reference",
                     # "validation", "decode", "unknown_profile"
    exc.position     # byte offset when known, else None
    str(exc)         # the message
```

`PdfError` also carries `recovered`, `filter_name`, `version`, `oid`, `gen`,
`field_name` and `predicate_name` (the relevant ones set, the rest `None`).

## Python API summary

| Member | Description |
|---|---|
| `parse`, `parse_with_password`, `parse_recovering`, `to_bytes` | Read/write files |
| `Document`, `Page`, `Value`, `Object`, `XrefSection`, `XrefEntry`, `Linearization` | The document model |
| `Operation`, `InlineImage`, `parse_content`, `decode_stream` | Content streams |
| `serialize`, `serialize_indirect` | COS serialization |
| `write`, `write_encrypted`, `write_conforming`, `write_pdfa4`, `write_pdfua2`, `write_wtpdf`, `write_incremental`, `write_linearized` | Writers |
| `Conformance`, `EncryptionOptions` | Writer options |
| `DocumentInfo`, `ViewerPreferences` | Metadata builders |
| `StructureElement`, `StructureChild`, `marked_content`, `artifact` | Tagged PDF |
| `Fit`, `Destination`, `LinkTarget`, `LinkAnnotation`, `OutlineItem`, `PageLabelRange` | Navigation |
| `TrueTypeFont`, `EmbeddedFont` | Font embedding |
| `validate`, `conforms`, `Diagnostic` | Conformance profiles |
| `conform`, `Report` | Conformance lens: diagnostics-v1 report |
| `page_to_drawing`, `document_to_drawing`, `drawing_to_document`, `ProjectedDrawing`, `LoweredDocument`, `Drawing`, `LossReport`, `LossEntry` | Eikogram projection |
| `arlington_*`, `Definitions`, `ObjectDefinition`, `FieldDefinition`, `PdfVersion`, `TypedObject`, `TypedValue`, `Finding`, `Coverage` | Arlington PDF Model |
| `Tokenizer`, `Token`, `Parser`, `Source` | The reading layer |
| `encode_name`, `decode_name`, `text_string` | Name/text helpers |
| `PdfError`, `ProjectionError` | Exceptions (subclasses of `ValueError`) |
| `PDF2_NAMESPACE`, `MATHML_NAMESPACE`, `ARLINGTON_MODEL_VERSION`, `__version__` | Constants |

## Typing

The package ships PEP 561 type information (`python/eikogram_pdf/py.typed`
and `__init__.pyi`), so mypy and pyright see the full API, including
`Literal` types for the enumerated option strings.

```sh
mypy --strict your_script.py
```

## Development

```sh
python3 -m venv .venv
. .venv/bin/activate
pip install maturin pytest mypy
maturin develop            # builds the extension into the venv
python -m pytest -q
mypy --strict tests/typecheck_usage.py   # checks the shipped stub

cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

Layout: the Rust extension crate is `src/lib.rs`; `python/eikogram_pdf/`
holds the package `__init__.py`, the type stub `__init__.pyi` and the
`py.typed` marker (maturin's mixed source layout, `python-source =
"python"`), and the compiled extension is placed inside the package at
build time.

`eikogram-pdf` is a crates.io dependency in `Cargo.toml`. To pick up a
newer engine release, bump the version there (and refresh `Cargo.lock`).

## License

BSD-3-Clause. Same as the engine.
