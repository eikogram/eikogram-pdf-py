"""Type stubs for the ``eikogram_pdf`` extension module.

Python bindings for the eikogram-pdf PDF document model: COS objects,
pages, content streams, the deterministic writer, metadata / structure /
navigation builders, font embedding, conformance validation and the
diagnostics-v1 report lens, the Eikogram drawing projection and the
Arlington PDF Model.

Exported names are also available as attributes of ``eikogram_pdf``.
"""

from typing import Any, Iterable, Literal, Mapping, Sequence

__version__: str
__all__: list[str]

BytesLike = bytes | bytearray | str
"""Binary or text input accepted by the reader, writer and builders."""

NameLike = bytes | str
"""A PDF name argument: raw bytes or text (encoded as UTF-8)."""

ValueKind = Literal[
    "boolean",
    "integer",
    "real",
    "name",
    "literal_string",
    "hex_string",
    "null",
    "array",
    "dictionary",
    "stream",
    "reference",
]
"""The kind of a COS ``Value``."""

PageMode = Literal[
    "use_none",
    "use_outlines",
    "use_thumbs",
    "full_screen",
    "use_oc",
    "use_attachments",
]
"""The catalog ``/PageMode`` values."""

PageLayout = Literal[
    "single_page",
    "one_column",
    "two_column_left",
    "two_column_right",
    "two_page_left",
    "two_page_right",
]
"""The catalog ``/PageLayout`` values."""

Direction = Literal["left_to_right", "right_to_left"]
"""The viewer-preferences ``/Direction`` values."""

PrintScaling = Literal["app_default", "none"]
"""The viewer-preferences ``/PrintScaling`` values."""

Duplex = Literal["simplex", "duplex_flip_short_edge", "duplex_flip_long_edge"]
"""The viewer-preferences ``/Duplex`` values."""

Trapped = Literal["true", "false", "unknown"]
"""The document-information ``/Trapped`` values."""

PdfA4Level = Literal["basic", "engineering", "file_attachments"]
"""PDF/A-4 conformance levels (ISO 19005-4:2020)."""

WtpdfLevel = Literal["reuse", "accessibility"]
"""WTPDF 1.0 conformance levels."""

Profile = Literal["pdfa4", "pdfua2", "wtpdf"]
"""The conformance profile to validate against."""

ConformProfile = Literal[
    "structural",
    "pdfa4",
    "pdf-a-4",
    "pdfua2",
    "pdf-ua-2",
    "wtpdf",
    "wtpdf-1-0",
]
"""A profile for ``conform()``: an argument name or a report id."""

Highlight = Literal["none", "invert", "outline", "push"]
"""A link annotation highlight mode (``/H``)."""

TabOrder = Literal["row", "column", "structure", "array", "widget"]
"""A page tab order (``/Tabs``)."""

PageLabelStyle = Literal[
    "decimal",
    "roman_upper",
    "roman_lower",
    "letters_upper",
    "letters_lower",
    "prefix_only",
]
"""The numbering style of a page-label range."""

FontOutline = Literal["true_type", "cff"]
"""How the glyph outlines of a parsed font are represented."""

PDF2_NAMESPACE: str
"""The PDF 2.0 standard structure namespace (s14.8.6)."""

MATHML_NAMESPACE: str
"""The MathML 3.0 namespace (s14.8.7)."""

ARLINGTON_MODEL_VERSION: str
"""The Arlington model version the vendored definitions are taken from."""

class PdfError(ValueError):
    """An error from the eikogram-pdf reader, writer or model."""

    kind: Literal[
        "lex",
        "syntax",
        "malformed_pdf",
        "serialize",
        "filter",
        "encryption",
        "unsupported_version",
        "object_reference",
        "validation",
        "decode",
        "unknown_profile",
    ]
    """The failure category."""
    position: int | None
    """The byte position where the failure was detected, when known."""
    recovered: bool | None
    """Whether a malformed file was recovered, when relevant."""
    filter_name: str | None
    """The stream filter name, for filter failures."""
    version: str | None
    """The unsupported PDF version, for version failures."""
    oid: int | None
    """The object number, for object-reference failures."""
    gen: int | None
    """The generation number, for object-reference failures."""
    field_name: str | None
    """The Arlington field name, for validation failures."""
    predicate_name: str | None
    """The Arlington predicate name, for validation failures."""

class ProjectionError(ValueError):
    """An error from an Eikogram drawing projection."""

    losses: list[LossEntry]
    """The loss entries explaining why the projection could not run."""

class Value:
    """A COS value: boolean, integer, real, name, literal or hexadecimal
    string, null, array, dictionary, stream or reference."""

    @staticmethod
    def from_boolean(value: bool) -> Value:
        """A boolean value."""

    @staticmethod
    def from_integer(value: int) -> Value:
        """An integer value."""

    @staticmethod
    def from_real(value: float) -> Value:
        """A real value."""

    @staticmethod
    def from_name(raw: NameLike) -> Value:
        """A PDF name (decoded; no leading slash)."""

    @staticmethod
    def from_string(data: BytesLike) -> Value:
        """A literal string ``(bytes)``."""

    @staticmethod
    def from_hex_string(data: BytesLike) -> Value:
        """A hexadecimal string ``<bytes>``."""

    @staticmethod
    def from_null() -> Value:
        """The null value."""

    @staticmethod
    def from_array(items: Sequence[Value]) -> Value:
        """An array of values."""

    @staticmethod
    def from_dictionary(
        entries: Mapping[str, Value] | Mapping[bytes, Value] | Sequence[tuple[Value, Value]],
    ) -> Value:
        """A dictionary: a Python dict with str/bytes keys (converted to PDF
        names) and Value values, or a sequence of (Value, Value) pairs."""

    @staticmethod
    def from_stream(
        entries: Mapping[str, Value] | Mapping[bytes, Value] | Sequence[tuple[Value, Value]],
        data: BytesLike,
    ) -> Value:
        """A stream object: a dictionary plus payload bytes."""

    @staticmethod
    def from_reference(oid: int, gen: int = 0) -> Value:
        """An indirect reference to object ``(oid, gen)``."""

    @property
    def kind(self) -> ValueKind:
        """The value kind."""

    @property
    def boolean(self) -> bool | None:
        """The boolean payload, when this is a boolean."""

    @property
    def integer(self) -> int | None:
        """The integer payload, when this is an integer."""

    @property
    def real(self) -> float | None:
        """The real payload, when this is a real."""

    @property
    def name(self) -> bytes | None:
        """The decoded name bytes, when this is a name."""

    @property
    def bytes(self) -> bytes | None:
        """The string payload of a literal or hexadecimal string."""

    @property
    def items(self) -> list[Value] | None:
        """The array items, when this is an array."""

    @property
    def entries(self) -> list[tuple[Value, Value]] | None:
        """The dictionary entries (also a stream's dictionary entries)."""

    @property
    def data(self) -> bytes | None:
        """The stream payload bytes, when this is a stream."""

    @property
    def oid(self) -> int | None:
        """The object number of a reference."""

    @property
    def gen(self) -> int | None:
        """The generation number of a reference."""

    def get(self, key: NameLike) -> Value | None:
        """Look up a name key in a dictionary or stream dictionary."""

    def __eq__(self, other: object) -> bool: ...

class Object:
    """A COS value wrapped with its object number and generation."""

    @staticmethod
    def direct(value: Value) -> Object:
        """A direct (non-indirect) object wrapping ``value``."""

    @staticmethod
    def indirect(value: Value, oid: int, gen: int) -> Object:
        """An indirect object: ``value`` at object number ``oid``, generation ``gen``."""

    @property
    def value(self) -> Value:
        """The wrapped COS value."""

    @property
    def oid(self) -> int:
        """The object number (zero for a direct object)."""

    @property
    def gen(self) -> int:
        """The generation number."""

    @property
    def is_indirect(self) -> bool:
        """Whether this object is indirect (``oid > 0``)."""

    def reference(self) -> Value:
        """The indirect reference denoting this object."""

    def deref(self, document: Document, value: Value) -> Value:
        """Resolve a reference through ``document``; other values pass through."""

class XrefEntry:
    """One cross-reference entry."""

    @property
    def oid(self) -> int: ...
    @property
    def gen(self) -> int: ...
    @property
    def kind(self) -> Literal["in_use", "free", "compressed"]: ...
    @property
    def offset(self) -> int | None:
        """The byte offset of an in-use entry."""

    @property
    def next_free(self) -> int | None:
        """The next free object number of a free entry."""

    @property
    def objstm_oid(self) -> int | None:
        """The object stream number of a compressed entry."""

    @property
    def index(self) -> int | None:
        """The index inside the object stream of a compressed entry."""

class XrefSection:
    """One cross-reference section: the entries plus the trailer that follows."""

    def __init__(self) -> None: ...
    @property
    def entries(self) -> list[XrefEntry]:
        """The entries in section order."""

    def add_in_use(self, oid: int, gen: int, offset: int) -> None: ...
    def add_free(self, oid: int, gen: int, next_free: int) -> None: ...
    def add_compressed(self, oid: int, objstm_oid: int, index: int) -> None: ...
    def add(self, oid: int, gen: int, offset: int, in_use: bool) -> None: ...
    def entry(self, oid: int) -> XrefEntry | None: ...
    def merge_gaps(self, earlier: XrefSection) -> None: ...
    def __len__(self) -> int: ...

class Linearization:
    """The linearization parameters (Annex F) of a linearized file."""

    @property
    def version(self) -> str: ...
    @property
    def file_length(self) -> int | None: ...
    @property
    def first_page_offset(self) -> int | None: ...
    @property
    def first_page_end(self) -> int | None: ...
    @property
    def page_count(self) -> int | None: ...
    @property
    def hint_stream_offset(self) -> int | None: ...
    @property
    def primary_hint(self) -> tuple[int, int] | None: ...

class Page:
    """A view of one page of a document."""

    @property
    def index(self) -> int:
        """The page's zero-based position in document order."""

    @property
    def oid(self) -> int | None:
        """The page dictionary's object number, when indirect."""

    @property
    def document(self) -> Document:
        """The owning document."""

    @property
    def dict(self) -> Value:
        """The page dictionary."""

    @property
    def media_box(self) -> list[float] | None:
        """The inherited /MediaBox as [llx, lly, urx, ury]."""

    @property
    def crop_box(self) -> list[float] | None:
        """The inherited /CropBox as [llx, lly, urx, ury]."""

    @property
    def rotate(self) -> int:
        """The inherited /Rotate value in degrees clockwise (0 when absent)."""

    @property
    def resources(self) -> Value | None:
        """The inherited /Resources dictionary, when present."""

    def content_streams(self) -> list[Value]:
        """The page's content-stream objects, resolved and in order."""

    def content_bytes(self) -> bytes:
        """The concatenated, filter-decoded content-stream bytes."""

    def resource(self, category: NameLike, name: NameLike) -> Value | None:
        """Resolve an entry in one category of the page resources."""

    def font(self, name: NameLike) -> Value | None:
        """A font resource by name."""

    def xobject(self, name: NameLike) -> Value | None:
        """An XObject resource by name."""

    def color_space(self, name: NameLike) -> Value | None:
        """A colour-space resource by name."""

    def ext_gstate(self, name: NameLike) -> Value | None:
        """An extended graphics-state resource by name."""

    def to_drawing(self) -> Drawing:
        """Project this page through the eikogram projection contract."""

class Operation:
    """One content-stream operator invocation."""

    @property
    def kind(self) -> Literal["operator"]: ...
    @property
    def operator(self) -> bytes:
        """The operator keyword, e.g. ``b"Tj"``."""

    @property
    def operands(self) -> list[Value]:
        """The operands, in source order."""

    @property
    def position(self) -> int:
        """The byte offset of the operator keyword in the content stream."""

class InlineImage:
    """One ``BI ... ID ... EI`` inline image."""

    @property
    def kind(self) -> Literal["inline_image"]: ...
    @property
    def header(self) -> list[tuple[bytes, Value]]:
        """The header entries with abbreviated keys expanded, in source order."""

    @property
    def data(self) -> bytes:
        """The raw image payload between ``ID`` and ``EI``."""

class Conformance:
    """What a written file declares conformance to."""

    def __init__(
        self,
        pdfa4: PdfA4Level | None = None,
        pdfua2: bool = False,
        wtpdf: WtpdfLevel | None = None,
        lang: str | None = None,
    ) -> None: ...
    @property
    def pdfa4(self) -> PdfA4Level | None: ...
    @pdfa4.setter
    def pdfa4(self, value: PdfA4Level | None) -> None: ...
    @property
    def pdfua2(self) -> bool: ...
    @pdfua2.setter
    def pdfua2(self, value: bool) -> None: ...
    @property
    def wtpdf(self) -> WtpdfLevel | None: ...
    @wtpdf.setter
    def wtpdf(self, value: WtpdfLevel | None) -> None: ...
    @property
    def lang(self) -> str: ...
    @lang.setter
    def lang(self, value: str) -> None: ...

class EncryptionOptions:
    """Options for writing a PDF 2.0 AES-256 encrypted file (V 5, R 6)."""

    def __init__(
        self,
        user_password: BytesLike | None = None,
        owner_password: BytesLike | None = None,
        permissions: int = -4,
        encrypt_metadata: bool = True,
    ) -> None: ...
    @property
    def user_password(self) -> bytes: ...
    @user_password.setter
    def user_password(self, value: BytesLike) -> None: ...
    @property
    def owner_password(self) -> bytes: ...
    @owner_password.setter
    def owner_password(self, value: BytesLike) -> None: ...
    @property
    def permissions(self) -> int: ...
    @permissions.setter
    def permissions(self, value: int) -> None: ...
    @property
    def encrypt_metadata(self) -> bool: ...
    @encrypt_metadata.setter
    def encrypt_metadata(self, value: bool) -> None: ...

class DocumentInfo:
    """The document information dictionary (s14.3.3, Table 349)."""

    def __init__(
        self,
        title: str | None = None,
        author: str | None = None,
        subject: str | None = None,
        keywords: str | None = None,
        creator: str | None = None,
        producer: str | None = None,
        creation_date: str | None = None,
        mod_date: str | None = None,
        trapped: Trapped | None = None,
    ) -> None: ...
    @property
    def title(self) -> str | None: ...
    @title.setter
    def title(self, value: str | None) -> None: ...
    @property
    def author(self) -> str | None: ...
    @author.setter
    def author(self, value: str | None) -> None: ...
    @property
    def subject(self) -> str | None: ...
    @subject.setter
    def subject(self, value: str | None) -> None: ...
    @property
    def keywords(self) -> str | None: ...
    @keywords.setter
    def keywords(self, value: str | None) -> None: ...
    @property
    def creator(self) -> str | None: ...
    @creator.setter
    def creator(self, value: str | None) -> None: ...
    @property
    def producer(self) -> str | None: ...
    @producer.setter
    def producer(self, value: str | None) -> None: ...
    @property
    def creation_date(self) -> str | None: ...
    @creation_date.setter
    def creation_date(self, value: str | None) -> None: ...
    @property
    def mod_date(self) -> str | None: ...
    @mod_date.setter
    def mod_date(self, value: str | None) -> None: ...
    @property
    def trapped(self) -> Trapped | None: ...
    @trapped.setter
    def trapped(self, value: Trapped | None) -> None: ...

class ViewerPreferences:
    """The viewer preferences dictionary (s12.2, Table 147)."""

    def __init__(
        self,
        hide_toolbar: bool | None = None,
        hide_menubar: bool | None = None,
        hide_window_ui: bool | None = None,
        fit_window: bool | None = None,
        center_window: bool | None = None,
        display_doc_title: bool | None = None,
        non_full_screen_page_mode: PageMode | None = None,
        direction: Direction | None = None,
        print_scaling: PrintScaling | None = None,
        duplex: Duplex | None = None,
        pick_tray_by_pdf_size: bool | None = None,
        print_page_range: Sequence[tuple[int, int]] | None = None,
        num_copies: int | None = None,
    ) -> None: ...
    def to_value(self) -> Value:
        """The current dictionary as a ``Value``."""

    @property
    def hide_toolbar(self) -> bool | None: ...
    @hide_toolbar.setter
    def hide_toolbar(self, value: bool | None) -> None: ...
    @property
    def hide_menubar(self) -> bool | None: ...
    @hide_menubar.setter
    def hide_menubar(self, value: bool | None) -> None: ...
    @property
    def hide_window_ui(self) -> bool | None: ...
    @hide_window_ui.setter
    def hide_window_ui(self, value: bool | None) -> None: ...
    @property
    def fit_window(self) -> bool | None: ...
    @fit_window.setter
    def fit_window(self, value: bool | None) -> None: ...
    @property
    def center_window(self) -> bool | None: ...
    @center_window.setter
    def center_window(self, value: bool | None) -> None: ...
    @property
    def display_doc_title(self) -> bool | None: ...
    @display_doc_title.setter
    def display_doc_title(self, value: bool | None) -> None: ...
    @property
    def non_full_screen_page_mode(self) -> PageMode | None: ...
    @non_full_screen_page_mode.setter
    def non_full_screen_page_mode(self, value: PageMode | None) -> None: ...
    @property
    def direction(self) -> Direction | None: ...
    @direction.setter
    def direction(self, value: Direction | None) -> None: ...
    @property
    def print_scaling(self) -> PrintScaling | None: ...
    @print_scaling.setter
    def print_scaling(self, value: PrintScaling | None) -> None: ...
    @property
    def duplex(self) -> Duplex | None: ...
    @duplex.setter
    def duplex(self, value: Duplex | None) -> None: ...
    @property
    def pick_tray_by_pdf_size(self) -> bool | None: ...
    @pick_tray_by_pdf_size.setter
    def pick_tray_by_pdf_size(self, value: bool | None) -> None: ...
    @property
    def print_page_range(self) -> list[tuple[int, int]] | None: ...
    @print_page_range.setter
    def print_page_range(self, value: Sequence[tuple[int, int]] | None) -> None: ...
    @property
    def num_copies(self) -> int | None: ...
    @num_copies.setter
    def num_copies(self, value: int | None) -> None: ...

class Document:
    """A PDF document: the object table, trailer, cross-reference section
    and the page tree facade."""

    def __init__(self) -> None: ...
    @property
    def version(self) -> str | None: ...
    @version.setter
    def version(self, value: str | None) -> None: ...
    @property
    def linearization(self) -> Linearization | None: ...
    @property
    def xref(self) -> XrefSection | None: ...
    @property
    def trailer(self) -> Value | None: ...
    @trailer.setter
    def trailer(self, value: Value | None) -> None: ...
    @property
    def objects(self) -> dict[int, Object]:
        """All indirect objects, keyed by object number."""

    def __len__(self) -> int: ...
    def object(self, oid: int, gen: int = 0) -> Object | None: ...
    def insert(self, object: Object) -> None: ...
    def catalog(self) -> Value | None: ...
    def pages(self) -> list[Page]: ...
    def page(self, index: int) -> Page | None: ...
    def set_info(self, info: DocumentInfo) -> int: ...
    def set_viewer_preferences(self, preferences: ViewerPreferences) -> None: ...
    def set_page_mode(self, mode: PageMode) -> None: ...
    def set_page_layout(self, layout: PageLayout) -> None: ...
    def set_structure_tree(self, root: StructureElement) -> int: ...
    def set_role_map(
        self, tree_oid: int, mappings: Mapping[str, str] | Sequence[tuple[str, str]]
    ) -> None: ...
    def set_class_map(
        self,
        tree_oid: int,
        classes: Mapping[str, Value] | Sequence[tuple[str, Value]],
    ) -> None: ...
    def embed_true_type_font(
        self, page: int, resource_name: str, font_data: BytesLike, text: str
    ) -> EmbeddedFont: ...
    def embed_font_face(
        self,
        page: int,
        resource_name: str,
        font_data: BytesLike,
        face_index: int,
        text: str,
    ) -> EmbeddedFont: ...
    def add_link_annotation(self, page: int, link: LinkAnnotation) -> int: ...
    def set_page_tab_order(self, page: int, order: TabOrder) -> None: ...
    def set_named_destinations(
        self, entries: Mapping[str, Destination] | Sequence[tuple[str, Destination]]
    ) -> int | None: ...
    def set_outline(self, items: Sequence[OutlineItem]) -> int | None: ...
    def set_page_labels(self, ranges: Sequence[PageLabelRange]) -> None: ...
    def to_drawing(self) -> Drawing:
        """Project the first page through the eikogram projection contract."""

    @staticmethod
    def from_drawing(drawing: Drawing) -> Document:
        """Lower a drawing into a one-page document."""

class StructureChild:
    """One child of a structure element (``/K``)."""

    @property
    def kind(self) -> Literal["mcid", "element", "annotation"]: ...
    @property
    def mcid(self) -> int | None: ...
    @property
    def element(self) -> StructureElement | None: ...
    @property
    def annotation_oid(self) -> int | None: ...

class StructureElement:
    """One structure element dictionary (s14.7.2, Table 355)."""

    def __init__(self, role: str) -> None: ...
    @staticmethod
    def mathml(role: str) -> StructureElement:
        """An element in the MathML 3.0 namespace."""

    def with_page(self, page: int) -> StructureElement: ...
    def with_mcid(self, mcid: int) -> StructureElement: ...
    def with_child(self, child: StructureElement) -> StructureElement: ...
    def with_annotation(self, annotation_oid: int) -> StructureElement: ...
    def with_ref(self, index: int) -> StructureElement: ...
    def with_alt(self, alt: str) -> StructureElement: ...
    def with_actual_text(self, actual_text: str) -> StructureElement: ...
    def with_lang(self, lang: str) -> StructureElement: ...
    def with_class(self, class_name: str) -> StructureElement: ...
    def with_attributes(self, attributes: Value) -> StructureElement: ...
    @property
    def role(self) -> str: ...
    @property
    def is_mathml(self) -> bool: ...
    @property
    def page(self) -> int | None: ...
    @property
    def children(self) -> list[StructureChild]: ...
    @property
    def refs(self) -> list[int]: ...
    @property
    def alt(self) -> str | None: ...
    @property
    def actual_text(self) -> str | None: ...
    @property
    def lang(self) -> str | None: ...
    @property
    def classes(self) -> list[str]: ...
    @property
    def attributes(self) -> Value | None: ...

class Fit:
    """A destination fit: the view parameters that follow the page reference."""

    @staticmethod
    def xyz(left: float | None = None, top: float | None = None, zoom: float | None = None) -> Fit: ...
    @staticmethod
    def fit() -> Fit: ...
    @staticmethod
    def fit_h(top: float | None = None) -> Fit: ...
    @staticmethod
    def fit_v(left: float | None = None) -> Fit: ...
    @staticmethod
    def fit_r(left: float, bottom: float, right: float, top: float) -> Fit: ...
    @staticmethod
    def fit_b() -> Fit: ...
    @staticmethod
    def fit_bh(top: float | None = None) -> Fit: ...
    @staticmethod
    def fit_bv(left: float | None = None) -> Fit: ...
    @property
    def kind(
        self,
    ) -> Literal["xyz", "fit", "fit_h", "fit_v", "fit_r", "fit_b", "fit_bh", "fit_bv"]: ...
    @property
    def left(self) -> float | None: ...
    @property
    def top(self) -> float | None: ...
    @property
    def zoom(self) -> float | None: ...
    @property
    def bottom(self) -> float | None: ...
    @property
    def right(self) -> float | None: ...
    def __eq__(self, other: object) -> bool: ...

class Destination:
    """An explicit destination (s12.3.2.2): a page plus the view fit."""

    def __init__(self, page: int, fit: Fit | None = None) -> None: ...
    @staticmethod
    def fit_h(page: int, top: float | None = None) -> Destination: ...
    @staticmethod
    def fit_v(page: int, left: float | None = None) -> Destination: ...
    @staticmethod
    def xyz(
        page: int,
        left: float | None = None,
        top: float | None = None,
        zoom: float | None = None,
    ) -> Destination: ...
    @property
    def page(self) -> int: ...
    @property
    def fit(self) -> Fit: ...
    def array(self, page_ref: Value) -> Value: ...
    def to_value(self, document: Document) -> Value | None: ...
    def __eq__(self, other: object) -> bool: ...

class LinkTarget:
    """What happens when a link annotation or outline item is activated."""

    @staticmethod
    def from_destination(destination: Destination) -> LinkTarget: ...
    @staticmethod
    def from_named(name: NameLike) -> LinkTarget: ...
    @staticmethod
    def from_uri(uri: str) -> LinkTarget: ...
    @property
    def kind(self) -> Literal["destination", "named_destination", "uri"]: ...
    @property
    def destination(self) -> Destination | None: ...
    @property
    def name(self) -> bytes | None: ...
    @property
    def uri(self) -> str | None: ...

class LinkAnnotation:
    """A link annotation (s12.5.6.5)."""

    def __init__(
        self,
        rect: Sequence[float],
        target: LinkTarget,
        contents: str | None = None,
        border: Sequence[float] | None = None,
        highlight: Highlight | None = None,
        struct_parent: int | None = None,
        quad_points: Sequence[float] | None = None,
    ) -> None: ...
    @property
    def rect(self) -> list[float]: ...
    @property
    def target(self) -> LinkTarget: ...
    @property
    def contents(self) -> str | None: ...
    @property
    def border(self) -> list[float] | None: ...
    @property
    def highlight(self) -> Highlight | None: ...
    @property
    def struct_parent(self) -> int | None: ...
    @property
    def quad_points(self) -> list[float] | None: ...
    def __eq__(self, other: object) -> bool: ...

class OutlineItem:
    """One outline item of the document outline tree (s12.3.3)."""

    def __init__(
        self,
        title: str,
        target: LinkTarget | None = None,
        children: Sequence[OutlineItem] | None = None,
        open: bool = True,
    ) -> None: ...
    @property
    def title(self) -> str: ...
    @property
    def target(self) -> LinkTarget | None: ...
    @property
    def children(self) -> list[OutlineItem]: ...
    @property
    def open(self) -> bool: ...

class PageLabelRange:
    """One page-labelling range (s12.4.2)."""

    def __init__(
        self,
        start: int,
        style: PageLabelStyle,
        prefix: str | None = None,
        start_number: int | None = None,
    ) -> None: ...
    @property
    def start(self) -> int: ...
    @property
    def style(self) -> PageLabelStyle: ...
    @property
    def prefix(self) -> str: ...
    @property
    def start_number(self) -> int | None: ...

class TrueTypeFont:
    """A TrueType or OpenType (sfnt) font parsed for embedding."""

    @staticmethod
    def parse(data: BytesLike) -> TrueTypeFont: ...
    @staticmethod
    def parse_face(data: BytesLike, index: int) -> TrueTypeFont: ...
    @staticmethod
    def parse_collection(data: BytesLike) -> list[TrueTypeFont]: ...
    @property
    def outline(self) -> FontOutline: ...
    @property
    def is_cff(self) -> bool: ...
    @property
    def units_per_em(self) -> int: ...
    @property
    def num_glyphs(self) -> int: ...
    @property
    def postscript_name(self) -> str | None: ...
    def glyph_id(self, codepoint: str | int) -> int | None: ...
    def advance_width(self, gid: int) -> int: ...
    def advance_height(self, gid: int) -> int | None: ...
    def vertical_origin(self, gid: int) -> int | None: ...
    def glyph_data(self, gid: int) -> bytes: ...
    def subset(self, gids: Iterable[int]) -> bytes: ...

class EmbeddedFont:
    """A font embedded as a Type0 font with an Identity-H encoding."""

    @property
    def font_oid(self) -> int: ...
    @property
    def encoded(self) -> bytes: ...
    @property
    def tag(self) -> str: ...
    @property
    def glyphs(self) -> list[tuple[str, int]]: ...
    def hex(self) -> str: ...

class Diagnostic:
    """One conformance diagnostic: a stable code, a severity and a message."""

    @property
    def code(self) -> str: ...
    @property
    def severity(self) -> Literal["error", "warning"]: ...
    @property
    def message(self) -> str: ...

class Report:
    """A diagnostics-v1 conformance report."""

    @property
    def valid(self) -> bool: ...
    @property
    def producer_name(self) -> str: ...
    @property
    def producer_version(self) -> str: ...
    @property
    def profile_id(self) -> str: ...
    @property
    def errors(self) -> int: ...
    @property
    def warnings(self) -> int: ...
    @property
    def infos(self) -> int: ...
    def to_json(self) -> str:
        """The canonical diagnostics-v1 JSON report."""
    def to_dict(self) -> dict[str, Any]:
        """The report as a plain ``dict``."""

class LossEntry:
    """One recorded loss of a projection: a stable code and a detail."""

    @property
    def code(self) -> str: ...
    @property
    def detail(self) -> str: ...

class LossReport:
    """The report a projection carries: empty when faithful, one entry per
    loss when loud."""

    def __init__(self) -> None: ...
    @staticmethod
    def loss(code: str, detail: str) -> LossReport: ...
    @property
    def entries(self) -> list[LossEntry]: ...
    @property
    def is_faithful(self) -> bool: ...
    def push(self, code: str, detail: str) -> None: ...
    def merge(self, other: LossReport) -> None: ...
    def __len__(self) -> int: ...
    def __str__(self) -> str: ...

class Drawing:
    """The format-neutral Eikogram Drawing Model drawing."""

    @property
    def width(self) -> float: ...
    @property
    def height(self) -> float: ...
    @property
    def scale(self) -> int: ...
    @property
    def preamble(self) -> tuple[float, float]: ...
    @property
    def item_count(self) -> int: ...
    @property
    def item_kinds(self) -> list[str]: ...
    def __len__(self) -> int: ...
    def __eq__(self, other: object) -> bool: ...

class ProjectedDrawing:
    """The result of a successful page-to-drawing projection."""

    @property
    def drawing(self) -> Drawing: ...
    @property
    def loss(self) -> LossReport: ...
    @property
    def is_faithful(self) -> bool: ...

class LoweredDocument:
    """The result of a successful drawing-to-PDF lowering."""

    @property
    def document(self) -> Document: ...
    @property
    def loss(self) -> LossReport: ...
    @property
    def is_faithful(self) -> bool: ...

class FieldDefinition:
    """One field row of an Arlington TSV."""

    @property
    def key(self) -> str: ...
    @property
    def types_raw(self) -> str: ...
    @property
    def since_version(self) -> str: ...
    @property
    def deprecated_in(self) -> str: ...
    @property
    def required(self) -> str: ...
    @property
    def indirect_reference(self) -> str: ...
    @property
    def inheritable(self) -> bool: ...
    @property
    def default_value(self) -> str | None: ...
    @property
    def possible_values(self) -> str | None: ...
    @property
    def special_case(self) -> str | None: ...
    @property
    def link(self) -> str | None: ...
    @property
    def note(self) -> str: ...
    @property
    def types(self) -> list[str]: ...
    @property
    def always_required(self) -> bool: ...
    @property
    def is_predicated(self) -> bool: ...

class ObjectDefinition:
    """One Arlington object type definition (one TSV file)."""

    @property
    def name(self) -> str: ...
    @property
    def fields(self) -> list[FieldDefinition]: ...
    @property
    def keys(self) -> list[str]: ...
    @property
    def is_map(self) -> bool: ...
    @property
    def has_wildcard(self) -> bool: ...
    def field(self, key: str) -> FieldDefinition | None: ...

class Definitions:
    """The vendored Arlington object definitions."""

    def get(self, name: str) -> ObjectDefinition | None: ...
    def contains(self, name: str) -> bool: ...
    @property
    def names(self) -> list[str]: ...
    def __len__(self) -> int: ...
    def __contains__(self, name: str) -> bool: ...

class PdfVersion:
    """A PDF version number, ordered by ``(major, minor)``."""

    def __init__(self, major: int, minor: int) -> None: ...
    @staticmethod
    def latest() -> PdfVersion: ...
    @staticmethod
    def parse(text: str) -> PdfVersion | None: ...
    @staticmethod
    def from_tsv_cell(cell: str) -> PdfVersion | None: ...
    @property
    def major(self) -> int: ...
    @property
    def minor(self) -> int: ...
    def __str__(self) -> str: ...
    def __eq__(self, other: object) -> bool: ...

class TypedValue:
    """A COS value decoded by the Arlington type of its field."""

    @property
    def kind(
        self,
    ) -> Literal[
        "null",
        "boolean",
        "integer",
        "number",
        "bitmask",
        "name",
        "text",
        "ascii",
        "bytes",
        "date",
        "rectangle",
        "matrix",
        "array",
        "dictionary",
        "stream",
        "other",
    ]: ...
    @property
    def value(self) -> Any: ...

class Finding:
    """One field-validation finding."""

    @property
    def key(self) -> str: ...
    @property
    def message(self) -> str: ...

class TypedObject:
    """A COS dictionary or stream with its Arlington object definition."""

    @property
    def definition(self) -> ObjectDefinition | None: ...
    @property
    def type_name(self) -> str | None: ...
    @property
    def value(self) -> Value: ...
    @property
    def version(self) -> PdfVersion | None: ...
    def field_definition(self, key: str) -> FieldDefinition | None: ...
    def raw(self, key: str) -> Value | None: ...
    def get(self, key: str) -> TypedValue | None: ...
    def allowed_values(self, key: str) -> list[str]: ...
    def validate(self) -> list[Finding]: ...

class Coverage:
    """The coverage of the Arlington definitions by the typed layer."""

    @property
    def covered(self) -> list[str]: ...
    @property
    def not_applicable(self) -> list[str]: ...
    @property
    def gap(self) -> list[str]: ...
    @property
    def total(self) -> int: ...

class Token:
    """One token with the byte position it started at."""

    @property
    def kind(
        self,
    ) -> Literal[
        "true",
        "false",
        "null",
        "integer",
        "real",
        "name",
        "string",
        "hex_string",
        "array_open",
        "array_close",
        "dict_open",
        "dict_close",
        "keyword",
    ]: ...
    @property
    def position(self) -> int: ...
    @property
    def value(self) -> int | float | bytes | None: ...

class Tokenizer:
    """A pull-based tokenizer over PDF bytes."""

    def __init__(self, input: BytesLike) -> None: ...
    @staticmethod
    def at(input: BytesLike, pos: int) -> Tokenizer: ...
    @property
    def pos(self) -> int: ...
    @property
    def input(self) -> bytes: ...
    def peek(self) -> Token | None: ...
    def next_token(self) -> Token | None: ...

class Parser:
    """A recursive-descent COS parser over PDF bytes."""

    def __init__(self, input: BytesLike) -> None: ...
    def tokenizer_position(self) -> int: ...
    def parse_value(self) -> Value | None: ...
    def parse_indirect_object(self) -> tuple[int, int, Value] | None: ...

class Source:
    """The raw reading layer: bytes to a ``Document``."""

    @staticmethod
    def parse(input: BytesLike) -> Document: ...
    @staticmethod
    def parse_with_password(input: BytesLike, password: BytesLike) -> Document: ...
    @staticmethod
    def parse_recovering(input: BytesLike) -> Document: ...
    @staticmethod
    def to_bytes(document: Document) -> bytes: ...

def parse(input: BytesLike) -> Document:
    """Parse a complete PDF byte structure."""

def parse_with_password(input: BytesLike, password: BytesLike) -> Document:
    """Parse a PDF, supplying a password for encrypted documents."""

def parse_recovering(input: BytesLike) -> Document:
    """Parse a PDF with a scan-based cross-reference rebuild fallback."""

def to_bytes(document: Document) -> bytes:
    """Assemble file bytes back from a parsed document."""

def serialize(value: Value) -> bytes:
    """Serialize a COS value to bytes."""

def serialize_indirect(object: Object) -> bytes:
    """Serialize one indirect object (``oid gen obj ... endobj``) to bytes."""

def parse_content(input: BytesLike) -> list[Operation | InlineImage]:
    """Parse a content stream into operator invocations and inline images."""

def encode_name(raw: BytesLike) -> bytes:
    """Encode a PDF name to its wire bytes."""

def decode_name(raw: BytesLike) -> bytes:
    """Decode PDF name wire bytes to the decoded name."""

def text_string(text: str) -> Value:
    """A PDF text string (literal for ASCII, UTF-16BE with BOM otherwise)."""

def decode_stream(
    dictionary: Value | Mapping[str, Value] | Mapping[bytes, Value] | Sequence[tuple[Value, Value]],
    data: BytesLike,
) -> bytes:
    """Decode a stream's bytes through its filter pipeline."""

def write(document: Document) -> bytes:
    """Write ``document`` as deterministic PDF bytes."""

def write_encrypted(document: Document, options: EncryptionOptions) -> bytes:
    """Write ``document`` as a PDF 2.0 AES-256 encrypted file."""

def write_conforming(document: Document, conformance: Conformance) -> bytes:
    """Write ``document`` declaring the given conformance."""

def write_pdfa4(document: Document, level: PdfA4Level = "basic") -> bytes:
    """Write ``document`` as a PDF/A-4 file."""

def write_pdfua2(document: Document) -> bytes:
    """Write ``document`` as a PDF/UA-2 file."""

def write_wtpdf(document: Document, level: WtpdfLevel) -> bytes:
    """Write ``document`` as a WTPDF 1.0 file."""

def write_incremental(original: BytesLike, document: Document) -> bytes:
    """Append an incremental update for ``document`` to the original bytes."""

def write_linearized(document: Document) -> bytes:
    """Write ``document`` as a linearized PDF file."""

def marked_content(tag: str, mcid: int, content: str) -> str:
    """Wrap ``content`` in a marked-content sequence with tag and MCID."""

def artifact(content: str) -> str:
    """Wrap ``content`` as an artifact."""

def validate(document: Document, profile: Profile) -> list[Diagnostic]:
    """Validate ``document`` against a conformance profile."""

def conforms(document: Document, profile: Profile) -> bool:
    """Whether ``document`` has no conformance diagnostics for ``profile``."""

def conform(input: Document | BytesLike, profile: ConformProfile | None = None) -> Report:
    """Validate PDF bytes or a parsed document; return a diagnostics-v1 report."""

def page_to_drawing(page: Page) -> ProjectedDrawing:
    """Project one page into the Eikogram Drawing Model."""

def document_to_drawing(document: Document) -> ProjectedDrawing:
    """Project the first page of a document into the Eikogram Drawing Model."""

def drawing_to_document(drawing: Drawing) -> LoweredDocument:
    """Lower an Eikogram drawing back into a one-page PDF document."""

def arlington_definitions() -> Definitions:
    """The vendored Arlington model definitions."""

def arlington_object_definition(name: str) -> ObjectDefinition | None:
    """The Arlington object definition for ``name``, when present."""

def arlington_parse_object_definition(name: str, text: str) -> ObjectDefinition:
    """Parse one Arlington TSV text into an object definition."""

def arlington_classify(value: Value) -> ObjectDefinition | None:
    """Classify a COS value by its /Type (+ /Subtype) Arlington definition."""

def arlington_typed(document: Document, value: Value) -> TypedObject | None:
    """The Arlington-typed view of ``value`` against ``document``."""

def arlington_coverage() -> Coverage:
    """Compute the coverage of the Arlington definitions by the typed layer."""
