"""Typed usage sample for the eikogram_pdf stubs; checked with mypy --strict in CI.

Not collected by pytest (the file name does not match the test pattern).
"""

from typing import Any

import eikogram_pdf

V = eikogram_pdf.Value

# --- reading -------------------------------------------------------------
document: eikogram_pdf.Document = eikogram_pdf.parse(b"%PDF-1.7")
document_with_password: eikogram_pdf.Document = eikogram_pdf.parse_with_password(b"data", "pw")
document_recovered: eikogram_pdf.Document = eikogram_pdf.parse_recovering(b"data")
document_parsed_again: eikogram_pdf.Document = eikogram_pdf.parse(
    eikogram_pdf.to_bytes(document)
)

version: str | None = document.version
linearization: eikogram_pdf.Linearization | None = document.linearization
xref: eikogram_pdf.XrefSection | None = document.xref
trailer: eikogram_pdf.Value | None = document.trailer
catalog: eikogram_pdf.Value | None = document.catalog()
pages: list[eikogram_pdf.Page] = document.pages()
first_page: eikogram_pdf.Page | None = document.page(0)
object_count: int = len(document)
objects: dict[int, eikogram_pdf.Object] = document.objects
first_object: eikogram_pdf.Object | None = document.object(1, 0)
first_object_default_gen: eikogram_pdf.Object | None = document.object(1)

if first_page is not None:
    page_index: int = first_page.index
    page_oid: int | None = first_page.oid
    page_document: eikogram_pdf.Document = first_page.document
    page_dict: eikogram_pdf.Value = first_page.dict
    media_box: list[float] | None = first_page.media_box
    crop_box: list[float] | None = first_page.crop_box
    rotation: int = first_page.rotate
    resources: eikogram_pdf.Value | None = first_page.resources
    streams: list[eikogram_pdf.Value] = first_page.content_streams()
    content: bytes = first_page.content_bytes()
    font_resource: eikogram_pdf.Value | None = first_page.font(b"F1")
    xobject: eikogram_pdf.Value | None = first_page.xobject("Im1")
    color_space: eikogram_pdf.Value | None = first_page.color_space("CS0")
    graphics_state: eikogram_pdf.Value | None = first_page.ext_gstate("GS0")
    any_resource: eikogram_pdf.Value | None = first_page.resource("Font", "F1")

# --- COS values ----------------------------------------------------------
value_boolean: eikogram_pdf.Value = V.from_boolean(True)
value_integer: eikogram_pdf.Value = V.from_integer(5)
value_real: eikogram_pdf.Value = V.from_real(1.5)
value_name: eikogram_pdf.Value = V.from_name("Type")
value_string: eikogram_pdf.Value = V.from_string(b"hi")
value_hex: eikogram_pdf.Value = V.from_hex_string("h69")
value_null: eikogram_pdf.Value = V.from_null()
value_array: eikogram_pdf.Value = V.from_array([value_integer, value_name])
value_dictionary: eikogram_pdf.Value = V.from_dictionary({"Type": value_name})
value_pairs: eikogram_pdf.Value = V.from_dictionary(
    [(V.from_name("Type"), V.from_name("Catalog"))]
)
value_bytes_dict: eikogram_pdf.Value = V.from_dictionary({b"Type": value_name})
value_stream: eikogram_pdf.Value = V.from_stream({"Length": value_integer}, b"data")
value_reference: eikogram_pdf.Value = V.from_reference(3)
value_reference_gen: eikogram_pdf.Value = V.from_reference(3, 0)

kind: str = value_integer.kind
boolean_payload: bool | None = value_boolean.boolean
integer_payload: int | None = value_integer.integer
real_payload: float | None = value_real.real
name_payload: bytes | None = value_name.name
bytes_payload: bytes | None = value_string.bytes
items: list[eikogram_pdf.Value] | None = value_array.items
entries: list[tuple[eikogram_pdf.Value, eikogram_pdf.Value]] | None = value_dictionary.entries
stream_data: bytes | None = value_stream.data
reference_oid: int | None = value_reference.oid
reference_gen: int | None = value_reference.gen
looked_up: eikogram_pdf.Value | None = value_dictionary.get("Type")
looked_up_bytes: eikogram_pdf.Value | None = value_dictionary.get(b"Type")

obj: eikogram_pdf.Object = eikogram_pdf.Object.indirect(value_integer, 4, 0)
direct_obj: eikogram_pdf.Object = eikogram_pdf.Object.direct(value_integer)
object_value: eikogram_pdf.Value = obj.value
object_oid: int = obj.oid
object_gen: int = obj.gen
object_is_indirect: bool = obj.is_indirect
object_reference: eikogram_pdf.Value = obj.reference()
resolved: eikogram_pdf.Value = obj.deref(document, object_reference)

# --- writing -------------------------------------------------------------
written: bytes = eikogram_pdf.write(document)
written_encrypted: bytes = eikogram_pdf.write_encrypted(
    document, eikogram_pdf.EncryptionOptions(user_password="u", owner_password=b"o")
)
conformance: eikogram_pdf.Conformance = eikogram_pdf.Conformance(
    pdfa4="basic", pdfua2=True, wtpdf="reuse", lang="en"
)
written_conforming: bytes = eikogram_pdf.write_conforming(document, conformance)
written_pdfa4: bytes = eikogram_pdf.write_pdfa4(document, "basic")
written_pdfa4_default: bytes = eikogram_pdf.write_pdfa4(document)
written_pdfua2: bytes = eikogram_pdf.write_pdfua2(document)
written_wtpdf: bytes = eikogram_pdf.write_wtpdf(document, "accessibility")
written_incremental: bytes = eikogram_pdf.write_incremental(b"%PDF-1.7", document)
written_linearized: bytes = eikogram_pdf.write_linearized(document)
serialized: bytes = eikogram_pdf.serialize(value_dictionary)
serialized_indirect: bytes = eikogram_pdf.serialize_indirect(obj)

options: eikogram_pdf.EncryptionOptions = eikogram_pdf.EncryptionOptions()
options.user_password = b"new"
options.owner_password = "new-owner"
options.permissions = -4
options.encrypt_metadata = False
options_password: bytes = options.user_password

conformance.pdfa4 = None
conformance.wtpdf = "accessibility"
conformance.lang = "fr"
conformance_lang: str = conformance.lang

# --- content streams -----------------------------------------------------
items_parsed: list[eikogram_pdf.Operation | eikogram_pdf.InlineImage] = (
    eikogram_pdf.parse_content(b"1 0 0 1 0 0 cm")
)
for item in items_parsed:
    if isinstance(item, eikogram_pdf.Operation):
        operator_name: bytes = item.operator
        operands: list[eikogram_pdf.Value] = item.operands
        operator_position: int = item.position
    else:
        header: list[tuple[bytes, eikogram_pdf.Value]] = item.header
        inline_data: bytes = item.data

decoded_stream: bytes = eikogram_pdf.decode_stream({"Filter": V.from_name("FlateDecode")}, b"x")

# --- metadata ------------------------------------------------------------
document.set_info(eikogram_pdf.DocumentInfo(title="Title", trapped="true"))
document.set_viewer_preferences(
    eikogram_pdf.ViewerPreferences(hide_toolbar=True, direction="left_to_right")
)
document.set_page_mode("use_outlines")
document.set_page_layout("single_page")

info: eikogram_pdf.DocumentInfo = eikogram_pdf.DocumentInfo()
info.title = "Title"
info.trapped = None
preferences: eikogram_pdf.ViewerPreferences = eikogram_pdf.ViewerPreferences()
preferences.num_copies = 2
preferences_value: eikogram_pdf.Value = preferences.to_value()

# --- structure -----------------------------------------------------------
structure: eikogram_pdf.StructureElement = (
    eikogram_pdf.StructureElement("Document")
    .with_page(0)
    .with_child(eikogram_pdf.StructureElement("H1").with_mcid(0))
    .with_child(eikogram_pdf.StructureElement.mathml("math").with_mcid(1))
)
tree_oid: int = document.set_structure_tree(structure)
document.set_role_map(tree_oid, {"MyHeading": "H1"})
document.set_class_map(tree_oid, {"lead": value_dictionary})
children: list[eikogram_pdf.StructureChild] = structure.children
marked: str = eikogram_pdf.marked_content("H1", 0, "0 0 10 10 re f")
artifact_text: str = eikogram_pdf.artifact("0 0 1 1 re f")

# --- navigation ----------------------------------------------------------
destination: eikogram_pdf.Destination = eikogram_pdf.Destination(0, eikogram_pdf.Fit.fit())
destination_xyz: eikogram_pdf.Destination = eikogram_pdf.Destination.xyz(0, 1.0, 2.0, 3.0)
destination_value: eikogram_pdf.Value | None = destination.to_value(document)
link_target: eikogram_pdf.LinkTarget = eikogram_pdf.LinkTarget.from_uri("https://example.org/")
link: eikogram_pdf.LinkAnnotation = eikogram_pdf.LinkAnnotation(
    [0.0, 0.0, 10.0, 10.0], link_target, contents="link", highlight="invert"
)
annotation_oid: int = document.add_link_annotation(0, link)
document.set_page_tab_order(0, "row")
named_oid: int | None = document.set_named_destinations({"start": destination})
outline_oid: int | None = document.set_outline(
    [eikogram_pdf.OutlineItem("Title", target=link_target, open=True)]
)
document.set_page_labels([eikogram_pdf.PageLabelRange(0, "decimal", "A-", 1)])

# --- fonts ---------------------------------------------------------------
font: eikogram_pdf.TrueTypeFont = eikogram_pdf.TrueTypeFont.parse(b"font")
font_outline: str = font.outline
font_unit: int = font.units_per_em
font_glyph_count: int = font.num_glyphs
font_name: str | None = font.postscript_name
glyph: int | None = font.glyph_id("A")
glyph_int: int | None = font.glyph_id(65)
font_width: int = font.advance_width(1)
font_height: int | None = font.advance_height(1)
font_origin: int | None = font.vertical_origin(1)
font_data_bytes: bytes = font.glyph_data(1)
subset: bytes = font.subset({1, 2})
embedded: eikogram_pdf.EmbeddedFont = document.embed_true_type_font(0, "F1", b"font", "A")
embedded_face: eikogram_pdf.EmbeddedFont = document.embed_font_face(0, "F2", b"font", 0, "A")
embedded_hex: str = embedded.hex()
embedded_glyphs: list[tuple[str, int]] = embedded.glyphs

# --- conformance ---------------------------------------------------------
diagnostics: list[eikogram_pdf.Diagnostic] = eikogram_pdf.validate(document, "pdfa4")
is_conforming: bool = eikogram_pdf.conforms(document, "pdfua2")
for diagnostic in diagnostics:
    diagnostic_code: str = diagnostic.code
    diagnostic_severity: str = diagnostic.severity
    diagnostic_message: str = diagnostic.message
report: eikogram_pdf.Report = eikogram_pdf.conform(document, "pdf-a-4")
report_from_bytes: eikogram_pdf.Report = eikogram_pdf.conform(b"%PDF-2.0")
report_default: eikogram_pdf.Report = eikogram_pdf.conform(document)
report_valid: bool = report.valid
report_producer: str = report.producer_name
report_producer_version: str = report.producer_version
report_profile: str = report.profile_id
report_errors: int = report.errors
report_warnings: int = report.warnings
report_infos: int = report.infos
report_json: str = report.to_json()
report_dict: dict[str, Any] = report.to_dict()

# --- projection ----------------------------------------------------------
projected: eikogram_pdf.ProjectedDrawing = eikogram_pdf.page_to_drawing(document.pages()[0])
projected_from_document: eikogram_pdf.ProjectedDrawing = eikogram_pdf.document_to_drawing(document)
drawing: eikogram_pdf.Drawing = projected.drawing
drawing_width: float = drawing.width
drawing_height: float = drawing.height
drawing_kinds: list[str] = drawing.item_kinds
loss_report: eikogram_pdf.LossReport = projected.loss
loss_entries: list[eikogram_pdf.LossEntry] = loss_report.entries
loss_faithful: bool = loss_report.is_faithful
lowered: eikogram_pdf.LoweredDocument = eikogram_pdf.drawing_to_document(drawing)
lowered_document: eikogram_pdf.Document = lowered.document
lowered_loss: eikogram_pdf.LossReport = lowered.loss
maybe_drawing: eikogram_pdf.Drawing = document.to_drawing()
from_drawing: eikogram_pdf.Document = eikogram_pdf.Document.from_drawing(maybe_drawing)

# --- arlington -----------------------------------------------------------
definitions: eikogram_pdf.Definitions = eikogram_pdf.arlington_definitions()
page_definition: eikogram_pdf.ObjectDefinition | None = definitions.get("PageObject")
contained: bool = "PageObject" in definitions
definition_names: list[str] = definitions.names
if page_definition is not None:
    definition_name: str = page_definition.name
    fields: list[eikogram_pdf.FieldDefinition] = page_definition.fields
    definition_keys: list[str] = page_definition.keys
    field: eikogram_pdf.FieldDefinition | None = page_definition.field("MediaBox")
    if field is not None:
        field_key: str = field.key
        field_types: list[str] = field.types
        field_required: bool = field.always_required
found_definition: eikogram_pdf.ObjectDefinition | None = eikogram_pdf.arlington_object_definition(
    "PageObject"
)
parsed_definition: eikogram_pdf.ObjectDefinition = eikogram_pdf.arlington_parse_object_definition(
    "Custom", "Key\tType\nFoo\tinteger\n"
)
classified: eikogram_pdf.ObjectDefinition | None = eikogram_pdf.arlington_classify(value_dictionary)
typed: eikogram_pdf.TypedObject | None = eikogram_pdf.arlington_typed(document, value_dictionary)
if typed is not None:
    typed_name: str | None = typed.type_name
    typed_version: eikogram_pdf.PdfVersion | None = typed.version
    typed_raw: eikogram_pdf.Value | None = typed.raw("MediaBox")
    typed_value: eikogram_pdf.TypedValue | None = typed.get("Type")
    if typed_value is not None:
        typed_kind: str = typed_value.kind
        typed_payload: object = typed_value.value
    allowed: list[str] = typed.allowed_values("Type")
    findings: list[eikogram_pdf.Finding] = typed.validate()
coverage: eikogram_pdf.Coverage = eikogram_pdf.arlington_coverage()
coverage_total: int = coverage.total
parsed_version: eikogram_pdf.PdfVersion | None = eikogram_pdf.PdfVersion.parse("1.7")
latest_version: eikogram_pdf.PdfVersion = eikogram_pdf.PdfVersion.latest()

# --- tokenizer / parser --------------------------------------------------
tokenizer: eikogram_pdf.Tokenizer = eikogram_pdf.Tokenizer(b"<< >>")
token: eikogram_pdf.Token | None = tokenizer.next_token()
peeked: eikogram_pdf.Token | None = tokenizer.peek()
tokenizer_pos: int = tokenizer.pos
tokenizer_input: bytes = tokenizer.input
if token is not None:
    token_kind: str = token.kind
    token_position: int = token.position
    token_value: int | float | bytes | None = token.value

parser: eikogram_pdf.Parser = eikogram_pdf.Parser(b"1 0 obj endobj")
parsed_value: eikogram_pdf.Value | None = parser.parse_value()
parser_pos: int = parser.tokenizer_position()
indirect: tuple[int, int, eikogram_pdf.Value] | None = parser.parse_indirect_object()

encoded_name: bytes = eikogram_pdf.encode_name("A B")
decoded_name: bytes = eikogram_pdf.decode_name(b"/A#20B")
text_value: eikogram_pdf.Value = eikogram_pdf.text_string("Hi")
source_document: eikogram_pdf.Document = eikogram_pdf.Source.parse(b"%PDF-1.7")

# --- errors --------------------------------------------------------------
try:
    eikogram_pdf.parse(b"what")
except eikogram_pdf.PdfError as exc:
    message: str = str(exc)
    error_kind: str = exc.kind
    error_position: int | None = exc.position

try:
    eikogram_pdf.document_to_drawing(document)
except eikogram_pdf.ProjectionError as exc:
    projection_message: str = str(exc)
    projection_losses: list[eikogram_pdf.LossEntry] = exc.losses
