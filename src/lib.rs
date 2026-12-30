//! Python bindings for the `eikogram-pdf` PDF document model.
//!
//! The extension module is a thin PyO3 shell over the published
//! `eikogram-pdf` crate: the reader (COS objects, cross-reference tables,
//! pages, content streams), the deterministic writer (plain, encrypted,
//! conforming, incremental, linearized), the metadata / structure /
//! navigation builders and the Eikogram drawing projection all come from
//! the Rust core; this crate only converts between Python objects and the
//! core's data model.
//!
//! ```python
//! import eikogram_pdf
//!
//! document = eikogram_pdf.parse(data)
//! document.version                    # "1.7"
//! page = document.page(0)
//! page.media_box                      # [0.0, 0.0, 612.0, 792.0]
//! items = eikogram_pdf.parse_content(page.content_bytes())
//! out = eikogram_pdf.write(document)
//! ```

use std::collections::BTreeSet;
use std::sync::Arc;

use pyo3::create_exception;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyDict, PyList, PyTuple};
use pyo3::IntoPyObjectExt;

use ::eikogram_pdf as engine;

// ---------------------------------------------------------------------------
// Exceptions and error helpers
// ---------------------------------------------------------------------------

create_exception!(
    eikogram_pdf,
    PdfError,
    PyValueError,
    "An error from the eikogram-pdf reader, writer or model. Subclasses ValueError."
);

create_exception!(
    eikogram_pdf,
    ProjectionError,
    PyValueError,
    "An error from an Eikogram drawing projection. Subclasses ValueError."
);

fn error_kind(error: &engine::Error) -> &'static str {
    match error {
        engine::Error::Lex { .. } => "lex",
        engine::Error::Syntax { .. } => "syntax",
        engine::Error::MalformedPdf { .. } => "malformed_pdf",
        engine::Error::Serialize { .. } => "serialize",
        engine::Error::Filter { .. } => "filter",
        engine::Error::Encryption { .. } => "encryption",
        engine::Error::UnsupportedVersion { .. } => "unsupported_version",
        engine::Error::ObjectReference { .. } => "object_reference",
        engine::Error::Validation { .. } => "validation",
    }
}

/// Convert a core error into a `PdfError` carrying the structured fields.
fn pdf_error(error: engine::Error) -> PyErr {
    let message = error.to_string();
    let kind = error_kind(&error);
    let mut position: Option<usize> = None;
    let mut recovered: Option<bool> = None;
    let mut filter_name: Option<String> = None;
    let mut version: Option<String> = None;
    let mut oid: Option<i64> = None;
    let mut gen: Option<i64> = None;
    let mut field_name: Option<String> = None;
    let mut predicate_name: Option<String> = None;
    match &error {
        engine::Error::Lex { position: at, .. } | engine::Error::Syntax { position: at, .. } => {
            position = Some(*at);
        }
        engine::Error::MalformedPdf {
            position: at,
            recovered: was_recovered,
            ..
        } => {
            position = Some(*at);
            recovered = Some(*was_recovered);
        }
        engine::Error::Filter {
            filter_name: filter,
            ..
        } => filter_name = filter.clone(),
        engine::Error::UnsupportedVersion { version: v, .. } => version = v.clone(),
        engine::Error::ObjectReference {
            oid: object,
            gen: generation,
            ..
        } => {
            oid = *object;
            gen = *generation;
        }
        engine::Error::Validation {
            field_name: field,
            predicate_name: predicate,
            ..
        } => {
            field_name = field.clone();
            predicate_name = predicate.clone();
        }
        engine::Error::Serialize { .. } | engine::Error::Encryption { .. } => {}
    }
    let err = PdfError::new_err(message);
    Python::attach(|py| {
        let value = err.value(py);
        let _ = value.setattr("kind", kind);
        let _ = value.setattr("position", position);
        let _ = value.setattr("recovered", recovered);
        let _ = value.setattr("filter_name", filter_name);
        let _ = value.setattr("version", version);
        let _ = value.setattr("oid", oid);
        let _ = value.setattr("gen", gen);
        let _ = value.setattr("field_name", field_name);
        let _ = value.setattr("predicate_name", predicate_name);
    });
    err
}

/// Convert a failed projection's loss report into a `ProjectionError` whose
/// `losses` attribute carries the `LossEntry` list.
fn projection_error(report: ::eikogram::LossReport) -> PyErr {
    let message = report.to_string();
    let entries: Vec<LossEntry> = report.entries().iter().map(LossEntry::from_core).collect();
    let err = ProjectionError::new_err(message);
    Python::attach(|py| {
        let list = PyList::empty(py);
        for entry in entries {
            if let Ok(object) = Py::new(py, entry) {
                let _ = list.append(object);
            }
        }
        let _ = err.value(py).setattr("losses", list);
    });
    err
}

// ---------------------------------------------------------------------------
// Shared parsing / conversion helpers
// ---------------------------------------------------------------------------

/// Accept `bytes` (or any byte sequence) or `str` (encoded as UTF-8).
fn bytes_or_text(value: &Bound<'_, PyAny>, what: &str) -> PyResult<Vec<u8>> {
    if let Ok(bytes) = value.extract::<Vec<u8>>() {
        return Ok(bytes);
    }
    if let Ok(text) = value.extract::<String>() {
        return Ok(text.into_bytes());
    }
    Err(PdfError::new_err(format!("{what} must be bytes or str")))
}

/// Accept a `str` or `bytes` and return a `str` (bytes are decoded lossily).
fn text_or_bytes(value: &Bound<'_, PyAny>, what: &str) -> PyResult<String> {
    if let Ok(text) = value.extract::<String>() {
        return Ok(text);
    }
    if let Ok(bytes) = value.extract::<Vec<u8>>() {
        return Ok(String::from_utf8_lossy(&bytes).into_owned());
    }
    Err(PdfError::new_err(format!("{what} must be str or bytes")))
}

fn normalized_key(value: &str) -> String {
    value.trim().to_ascii_lowercase().replace(['-', ' '], "_")
}

fn parse_page_mode(value: &str) -> PyResult<engine::metadata::PageMode> {
    match normalized_key(value).as_str() {
        "use_none" => Ok(engine::metadata::PageMode::UseNone),
        "use_outlines" => Ok(engine::metadata::PageMode::UseOutlines),
        "use_thumbs" => Ok(engine::metadata::PageMode::UseThumbs),
        "full_screen" => Ok(engine::metadata::PageMode::FullScreen),
        "use_oc" => Ok(engine::metadata::PageMode::UseOC),
        "use_attachments" => Ok(engine::metadata::PageMode::UseAttachments),
        _ => Err(PdfError::new_err(format!(
            "unknown page mode {value:?} (expected 'use_none', 'use_outlines', 'use_thumbs', 'full_screen', 'use_oc' or 'use_attachments')"
        ))),
    }
}

fn page_mode_name(mode: engine::metadata::PageMode) -> &'static str {
    match mode {
        engine::metadata::PageMode::UseNone => "use_none",
        engine::metadata::PageMode::UseOutlines => "use_outlines",
        engine::metadata::PageMode::UseThumbs => "use_thumbs",
        engine::metadata::PageMode::FullScreen => "full_screen",
        engine::metadata::PageMode::UseOC => "use_oc",
        engine::metadata::PageMode::UseAttachments => "use_attachments",
    }
}

fn parse_page_layout(value: &str) -> PyResult<engine::metadata::PageLayout> {
    match normalized_key(value).as_str() {
        "single_page" => Ok(engine::metadata::PageLayout::SinglePage),
        "one_column" => Ok(engine::metadata::PageLayout::OneColumn),
        "two_column_left" => Ok(engine::metadata::PageLayout::TwoColumnLeft),
        "two_column_right" => Ok(engine::metadata::PageLayout::TwoColumnRight),
        "two_page_left" => Ok(engine::metadata::PageLayout::TwoPageLeft),
        "two_page_right" => Ok(engine::metadata::PageLayout::TwoPageRight),
        _ => Err(PdfError::new_err(format!(
            "unknown page layout {value:?} (expected 'single_page', 'one_column', 'two_column_left', 'two_column_right', 'two_page_left' or 'two_page_right')"
        ))),
    }
}

fn parse_direction(value: &str) -> PyResult<engine::metadata::Direction> {
    match normalized_key(value).as_str() {
        "left_to_right" => Ok(engine::metadata::Direction::LeftToRight),
        "right_to_left" => Ok(engine::metadata::Direction::RightToLeft),
        _ => Err(PdfError::new_err(format!(
            "unknown direction {value:?} (expected 'left_to_right' or 'right_to_left')"
        ))),
    }
}

fn direction_name(direction: engine::metadata::Direction) -> &'static str {
    match direction {
        engine::metadata::Direction::LeftToRight => "left_to_right",
        engine::metadata::Direction::RightToLeft => "right_to_left",
    }
}

fn parse_print_scaling(value: &str) -> PyResult<engine::metadata::PrintScaling> {
    match normalized_key(value).as_str() {
        "app_default" => Ok(engine::metadata::PrintScaling::AppDefault),
        "none" => Ok(engine::metadata::PrintScaling::None),
        _ => Err(PdfError::new_err(format!(
            "unknown print scaling {value:?} (expected 'app_default' or 'none')"
        ))),
    }
}

fn print_scaling_name(scaling: engine::metadata::PrintScaling) -> &'static str {
    match scaling {
        engine::metadata::PrintScaling::AppDefault => "app_default",
        engine::metadata::PrintScaling::None => "none",
    }
}

fn parse_duplex(value: &str) -> PyResult<engine::metadata::Duplex> {
    match normalized_key(value).as_str() {
        "simplex" => Ok(engine::metadata::Duplex::Simplex),
        "duplex_flip_short_edge" => Ok(engine::metadata::Duplex::DuplexFlipShortEdge),
        "duplex_flip_long_edge" => Ok(engine::metadata::Duplex::DuplexFlipLongEdge),
        _ => Err(PdfError::new_err(format!(
            "unknown duplex mode {value:?} (expected 'simplex', 'duplex_flip_short_edge' or 'duplex_flip_long_edge')"
        ))),
    }
}

fn duplex_name(duplex: engine::metadata::Duplex) -> &'static str {
    match duplex {
        engine::metadata::Duplex::Simplex => "simplex",
        engine::metadata::Duplex::DuplexFlipShortEdge => "duplex_flip_short_edge",
        engine::metadata::Duplex::DuplexFlipLongEdge => "duplex_flip_long_edge",
    }
}

fn parse_trapped(value: &str) -> PyResult<engine::metadata::Trapped> {
    match normalized_key(value).as_str() {
        "true" => Ok(engine::metadata::Trapped::True),
        "false" => Ok(engine::metadata::Trapped::False),
        "unknown" => Ok(engine::metadata::Trapped::Unknown),
        _ => Err(PdfError::new_err(format!(
            "unknown trapped value {value:?} (expected 'true', 'false' or 'unknown')"
        ))),
    }
}

fn trapped_name(trapped: engine::metadata::Trapped) -> &'static str {
    match trapped {
        engine::metadata::Trapped::True => "true",
        engine::metadata::Trapped::False => "false",
        engine::metadata::Trapped::Unknown => "unknown",
    }
}

fn parse_pdfa4_level(value: &str) -> PyResult<engine::writer::PdfA4Level> {
    match normalized_key(value).as_str() {
        "basic" => Ok(engine::writer::PdfA4Level::Basic),
        "engineering" => Ok(engine::writer::PdfA4Level::Engineering),
        "file_attachments" => Ok(engine::writer::PdfA4Level::FileAttachments),
        _ => Err(PdfError::new_err(format!(
            "unknown PDF/A-4 level {value:?} (expected 'basic', 'engineering' or 'file_attachments')"
        ))),
    }
}

fn pdfa4_level_name(level: engine::writer::PdfA4Level) -> &'static str {
    match level {
        engine::writer::PdfA4Level::Basic => "basic",
        engine::writer::PdfA4Level::Engineering => "engineering",
        engine::writer::PdfA4Level::FileAttachments => "file_attachments",
    }
}

fn parse_wtpdf_level(value: &str) -> PyResult<engine::writer::WtpdfLevel> {
    match normalized_key(value).as_str() {
        "reuse" => Ok(engine::writer::WtpdfLevel::Reuse),
        "accessibility" => Ok(engine::writer::WtpdfLevel::Accessibility),
        _ => Err(PdfError::new_err(format!(
            "unknown WTPDF level {value:?} (expected 'reuse' or 'accessibility')"
        ))),
    }
}

fn wtpdf_level_name(level: engine::writer::WtpdfLevel) -> &'static str {
    match level {
        engine::writer::WtpdfLevel::Reuse => "reuse",
        engine::writer::WtpdfLevel::Accessibility => "accessibility",
    }
}

fn parse_profile(value: &str) -> PyResult<engine::conformance::Profile> {
    let key = normalized_key(value).replace('_', "");
    match key.as_str() {
        "pdfa4" | "pdfa" => Ok(engine::conformance::Profile::PdfA4),
        "pdfua2" | "pdfua" => Ok(engine::conformance::Profile::PdfUA2),
        "wtpdf" => Ok(engine::conformance::Profile::Wtpdf),
        _ => Err(PdfError::new_err(format!(
            "unknown conformance profile {value:?} (expected 'pdfa4', 'pdfua2' or 'wtpdf')"
        ))),
    }
}

fn parse_highlight(value: &str) -> PyResult<engine::navigation::Highlight> {
    match normalized_key(value).as_str() {
        "none" => Ok(engine::navigation::Highlight::None),
        "invert" => Ok(engine::navigation::Highlight::Invert),
        "outline" => Ok(engine::navigation::Highlight::Outline),
        "push" => Ok(engine::navigation::Highlight::Push),
        _ => Err(PdfError::new_err(format!(
            "unknown highlight mode {value:?} (expected 'none', 'invert', 'outline' or 'push')"
        ))),
    }
}

fn highlight_name(highlight: engine::navigation::Highlight) -> &'static str {
    match highlight {
        engine::navigation::Highlight::None => "none",
        engine::navigation::Highlight::Invert => "invert",
        engine::navigation::Highlight::Outline => "outline",
        engine::navigation::Highlight::Push => "push",
    }
}

fn parse_tab_order(value: &str) -> PyResult<engine::navigation::TabOrder> {
    match normalized_key(value).as_str() {
        "row" => Ok(engine::navigation::TabOrder::Row),
        "column" => Ok(engine::navigation::TabOrder::Column),
        "structure" => Ok(engine::navigation::TabOrder::Structure),
        "array" => Ok(engine::navigation::TabOrder::Array),
        "widget" => Ok(engine::navigation::TabOrder::Widget),
        _ => Err(PdfError::new_err(format!(
            "unknown tab order {value:?} (expected 'row', 'column', 'structure', 'array' or 'widget')"
        ))),
    }
}

fn parse_page_label_style(value: &str) -> PyResult<engine::navigation::PageLabelStyle> {
    match normalized_key(value).as_str() {
        "decimal" => Ok(engine::navigation::PageLabelStyle::Decimal),
        "roman_upper" => Ok(engine::navigation::PageLabelStyle::RomanUpper),
        "roman_lower" => Ok(engine::navigation::PageLabelStyle::RomanLower),
        "letters_upper" => Ok(engine::navigation::PageLabelStyle::LettersUpper),
        "letters_lower" => Ok(engine::navigation::PageLabelStyle::LettersLower),
        "prefix_only" => Ok(engine::navigation::PageLabelStyle::PrefixOnly),
        _ => Err(PdfError::new_err(format!(
            "unknown page label style {value:?} (expected 'decimal', 'roman_upper', 'roman_lower', 'letters_upper', 'letters_lower' or 'prefix_only')"
        ))),
    }
}

fn page_label_style_name(style: engine::navigation::PageLabelStyle) -> &'static str {
    match style {
        engine::navigation::PageLabelStyle::Decimal => "decimal",
        engine::navigation::PageLabelStyle::RomanUpper => "roman_upper",
        engine::navigation::PageLabelStyle::RomanLower => "roman_lower",
        engine::navigation::PageLabelStyle::LettersUpper => "letters_upper",
        engine::navigation::PageLabelStyle::LettersLower => "letters_lower",
        engine::navigation::PageLabelStyle::PrefixOnly => "prefix_only",
    }
}

fn font_outline_name(outline: engine::fonts::FontOutline) -> &'static str {
    match outline {
        engine::fonts::FontOutline::TrueType => "true_type",
        engine::fonts::FontOutline::Cff => "cff",
    }
}

fn severity_name(severity: engine::conformance::Severity) -> &'static str {
    match severity {
        engine::conformance::Severity::Error => "error",
        engine::conformance::Severity::Warning => "warning",
    }
}

/// A Python `dict` (str/bytes keys become PDF names) or a sequence of
/// `(Value, Value)` pairs, converted to the crate's dictionary entries.
fn dictionary_entries(value: &Bound<'_, PyAny>) -> PyResult<Vec<(engine::Value, engine::Value)>> {
    if let Ok(dict) = value.cast::<PyDict>() {
        let mut entries = Vec::with_capacity(dict.len());
        for (key, item) in dict.iter() {
            let name = bytes_or_text(&key, "dictionary key")?;
            let item_value = item
                .extract::<PyRef<'_, Value>>()
                .map_err(|_| PdfError::new_err("dictionary values must be Value objects"))?;
            entries.push((engine::Value::Name(name), item_value.inner.clone()));
        }
        return Ok(entries);
    }
    if let Ok(existing) = value.extract::<PyRef<'_, Value>>() {
        match &existing.inner {
            engine::Value::Dictionary(entries) => return Ok(entries.clone()),
            engine::Value::Stream { dict, .. } => return Ok(dict.clone()),
            _ => {}
        }
    }
    let mut entries = Vec::new();
    let iter = value
        .try_iter()
        .map_err(|_| PdfError::new_err("expected a dict or a sequence of (Value, Value) pairs"))?;
    for item in iter {
        let item = item?;
        let pair = item.cast::<PyTuple>().map_err(|_| {
            PdfError::new_err("expected a dict or a sequence of (Value, Value) pairs")
        })?;
        if pair.len() != 2 {
            return Err(PdfError::new_err(
                "expected a dict or a sequence of (Value, Value) pairs",
            ));
        }
        let key = pair
            .get_item(0)?
            .extract::<PyRef<'_, Value>>()
            .map_err(|_| PdfError::new_err("dictionary keys must be Value objects"))?;
        let item_value = pair
            .get_item(1)?
            .extract::<PyRef<'_, Value>>()
            .map_err(|_| PdfError::new_err("dictionary values must be Value objects"))?;
        entries.push((key.inner.clone(), item_value.inner.clone()));
    }
    Ok(entries)
}

/// A Python `dict[str, str]` or a sequence of `(str, str)` pairs.
fn string_pairs(value: &Bound<'_, PyAny>) -> PyResult<Vec<(String, String)>> {
    if let Ok(dict) = value.cast::<PyDict>() {
        let mut out = Vec::with_capacity(dict.len());
        for (key, item) in dict.iter() {
            out.push((text_or_bytes(&key, "key")?, text_or_bytes(&item, "value")?));
        }
        return Ok(out);
    }
    let mut out = Vec::new();
    let iter = value
        .try_iter()
        .map_err(|_| PdfError::new_err("expected a dict or a sequence of (str, str) pairs"))?;
    for item in iter {
        let item = item?;
        let pair = item
            .cast::<PyTuple>()
            .map_err(|_| PdfError::new_err("expected a dict or a sequence of (str, str) pairs"))?;
        if pair.len() != 2 {
            return Err(PdfError::new_err(
                "expected a dict or a sequence of (str, str) pairs",
            ));
        }
        out.push((
            text_or_bytes(&pair.get_item(0)?, "key")?,
            text_or_bytes(&pair.get_item(1)?, "value")?,
        ));
    }
    Ok(out)
}

/// A Python `dict[str, Value]` or a sequence of `(str, Value)` pairs.
fn value_map(value: &Bound<'_, PyAny>) -> PyResult<Vec<(String, engine::Value)>> {
    if let Ok(dict) = value.cast::<PyDict>() {
        let mut out = Vec::with_capacity(dict.len());
        for (key, item) in dict.iter() {
            let name = text_or_bytes(&key, "class name")?;
            let item_value = item
                .extract::<PyRef<'_, Value>>()
                .map_err(|_| PdfError::new_err("class map values must be Value objects"))?;
            out.push((name, item_value.inner.clone()));
        }
        return Ok(out);
    }
    let mut out = Vec::new();
    let iter = value
        .try_iter()
        .map_err(|_| PdfError::new_err("expected a dict or a sequence of (str, Value) pairs"))?;
    for item in iter {
        let item = item?;
        let pair = item.cast::<PyTuple>().map_err(|_| {
            PdfError::new_err("expected a dict or a sequence of (str, Value) pairs")
        })?;
        if pair.len() != 2 {
            return Err(PdfError::new_err(
                "expected a dict or a sequence of (str, Value) pairs",
            ));
        }
        let name = text_or_bytes(&pair.get_item(0)?, "class name")?;
        let item_value = pair
            .get_item(1)?
            .extract::<PyRef<'_, Value>>()
            .map_err(|_| PdfError::new_err("class map values must be Value objects"))?;
        out.push((name, item_value.inner.clone()));
    }
    Ok(out)
}

/// A Python `dict[str, Destination]` or a sequence of `(str, Destination)`.
fn destination_pairs(
    value: &Bound<'_, PyAny>,
) -> PyResult<Vec<(String, engine::navigation::Destination)>> {
    if let Ok(dict) = value.cast::<PyDict>() {
        let mut out = Vec::with_capacity(dict.len());
        for (key, item) in dict.iter() {
            let name = text_or_bytes(&key, "destination name")?;
            let destination = item
                .extract::<PyRef<'_, Destination>>()
                .map_err(|_| PdfError::new_err("destination values must be Destination objects"))?;
            out.push((name, destination.inner.clone()));
        }
        return Ok(out);
    }
    let mut out = Vec::new();
    let iter = value.try_iter().map_err(|_| {
        PdfError::new_err("expected a dict or a sequence of (str, Destination) pairs")
    })?;
    for item in iter {
        let item = item?;
        let pair = item.cast::<PyTuple>().map_err(|_| {
            PdfError::new_err("expected a dict or a sequence of (str, Destination) pairs")
        })?;
        if pair.len() != 2 {
            return Err(PdfError::new_err(
                "expected a dict or a sequence of (str, Destination) pairs",
            ));
        }
        let name = text_or_bytes(&pair.get_item(0)?, "destination name")?;
        let destination = pair
            .get_item(1)?
            .extract::<PyRef<'_, Destination>>()
            .map_err(|_| PdfError::new_err("destination values must be Destination objects"))?;
        out.push((name, destination.inner.clone()));
    }
    Ok(out)
}

fn byte_literal(bytes: &[u8]) -> String {
    let mut out = String::from("b'");
    for &byte in bytes {
        match byte {
            b'\\' => out.push_str("\\\\"),
            b'\'' => out.push_str("\\'"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            0x20..=0x7e => out.push(byte as char),
            _ => out.push_str(&format!("\\x{byte:02x}")),
        }
    }
    out.push('\'');
    out
}

/// Python-style rendering of an optional value (`None` or the debug form).
fn py_option<T: std::fmt::Debug>(value: &Option<T>) -> String {
    match value {
        Some(value) => format!("{value:?}"),
        None => "None".to_string(),
    }
}

/// Python-style rendering of a bool (`True` / `False`).
fn py_bool(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}

// ---------------------------------------------------------------------------
// Value — the COS value layer
// ---------------------------------------------------------------------------

fn value_kind(value: &engine::Value) -> &'static str {
    match value {
        engine::Value::Boolean(_) => "boolean",
        engine::Value::Integer(_) => "integer",
        engine::Value::Real(_) => "real",
        engine::Value::Name(_) => "name",
        engine::Value::LiteralString(_) => "literal_string",
        engine::Value::HexString(_) => "hex_string",
        engine::Value::Null => "null",
        engine::Value::Array(_) => "array",
        engine::Value::Dictionary(_) => "dictionary",
        engine::Value::Stream { .. } => "stream",
        engine::Value::Reference { .. } => "reference",
    }
}

/// A COS value: boolean, integer, real, name, literal or hexadecimal
/// string, null, array, dictionary, stream or reference.
#[pyclass(name = "Value", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct Value {
    inner: engine::Value,
}

impl Value {
    fn from_core(inner: engine::Value) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl Value {
    /// A boolean value.
    #[staticmethod]
    fn from_boolean(value: bool) -> Self {
        Self::from_core(engine::Value::Boolean(value))
    }

    /// An integer value.
    #[staticmethod]
    fn from_integer(value: i64) -> Self {
        Self::from_core(engine::Value::Integer(value))
    }

    /// A real value.
    #[staticmethod]
    fn from_real(value: f64) -> Self {
        Self::from_core(engine::Value::Real(value))
    }

    /// A PDF name (decoded; no leading slash). Accepts `bytes` or `str`.
    #[staticmethod]
    fn from_name(raw: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self::from_core(engine::Value::Name(bytes_or_text(
            raw, "name",
        )?)))
    }

    /// A literal string `(bytes)`. Accepts `bytes` or `str`.
    #[staticmethod]
    fn from_string(data: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self::from_core(engine::Value::LiteralString(
            bytes_or_text(data, "data")?,
        )))
    }

    /// A hexadecimal string `<bytes>`. Accepts `bytes` or `str`.
    #[staticmethod]
    fn from_hex_string(data: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self::from_core(engine::Value::HexString(bytes_or_text(
            data, "data",
        )?)))
    }

    /// The null value.
    #[staticmethod]
    fn from_null() -> Self {
        Self::from_core(engine::Value::Null)
    }

    /// An array of values.
    #[staticmethod]
    fn from_array(items: Vec<PyRef<'_, Value>>) -> Self {
        Self::from_core(engine::Value::Array(
            items.iter().map(|item| item.inner.clone()).collect(),
        ))
    }

    /// A dictionary: a Python `dict` with `str`/`bytes` keys (converted to
    /// PDF names) and `Value` values, or a sequence of `(Value, Value)` pairs.
    #[staticmethod]
    fn from_dictionary(entries: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self::from_core(engine::Value::Dictionary(
            dictionary_entries(entries)?,
        )))
    }

    /// A stream object: a dictionary (as for `from_dictionary()`) plus
    /// payload bytes.
    #[staticmethod]
    fn from_stream(entries: &Bound<'_, PyAny>, data: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self::from_core(engine::Value::Stream {
            dict: dictionary_entries(entries)?,
            bytes: bytes_or_text(data, "data")?,
        }))
    }

    /// An indirect reference to object `(oid, gen)`.
    #[staticmethod]
    #[pyo3(signature = (oid, gen = 0))]
    fn from_reference(oid: i64, gen: i64) -> Self {
        Self::from_core(engine::Value::Reference { oid, gen })
    }

    /// The value kind: `"boolean"`, `"integer"`, `"real"`, `"name"`,
    /// `"literal_string"`, `"hex_string"`, `"null"`, `"array"`,
    /// `"dictionary"`, `"stream"` or `"reference"`.
    #[getter]
    fn kind(&self) -> &'static str {
        value_kind(&self.inner)
    }

    /// The boolean payload, when this is a boolean.
    #[getter]
    fn boolean(&self) -> Option<bool> {
        match &self.inner {
            engine::Value::Boolean(value) => Some(*value),
            _ => None,
        }
    }

    /// The integer payload, when this is an integer.
    #[getter]
    fn integer(&self) -> Option<i64> {
        match &self.inner {
            engine::Value::Integer(value) => Some(*value),
            _ => None,
        }
    }

    /// The real payload, when this is a real.
    #[getter]
    fn real(&self) -> Option<f64> {
        match &self.inner {
            engine::Value::Real(value) => Some(*value),
            _ => None,
        }
    }

    /// The decoded name bytes, when this is a name.
    #[getter]
    fn name(&self) -> Option<Vec<u8>> {
        match &self.inner {
            engine::Value::Name(name) => Some(name.clone()),
            _ => None,
        }
    }

    /// The string payload of a literal or hexadecimal string.
    #[getter]
    fn bytes(&self) -> Option<Vec<u8>> {
        self.inner.as_bytes().map(|bytes| bytes.to_vec())
    }

    /// The array items, when this is an array.
    #[getter]
    fn items(&self) -> Option<Vec<Value>> {
        match &self.inner {
            engine::Value::Array(items) => Some(
                items
                    .iter()
                    .cloned()
                    .map(Value::from_core)
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        }
    }

    /// The dictionary entries (also a stream's dictionary entries), as
    /// `(key, value)` pairs in insertion order.
    #[getter]
    fn entries(&self) -> Option<Vec<(Value, Value)>> {
        let entries = match &self.inner {
            engine::Value::Dictionary(entries) => entries,
            engine::Value::Stream { dict, .. } => dict,
            _ => return None,
        };
        Some(
            entries
                .iter()
                .map(|(key, value)| {
                    (
                        Value::from_core(key.clone()),
                        Value::from_core(value.clone()),
                    )
                })
                .collect(),
        )
    }

    /// The stream payload bytes, when this is a stream.
    #[getter]
    fn data(&self) -> Option<Vec<u8>> {
        match &self.inner {
            engine::Value::Stream { bytes, .. } => Some(bytes.clone()),
            _ => None,
        }
    }

    /// The object number of a reference.
    #[getter]
    fn oid(&self) -> Option<i64> {
        match &self.inner {
            engine::Value::Reference { oid, .. } => Some(*oid),
            _ => None,
        }
    }

    /// The generation number of a reference.
    #[getter]
    fn gen(&self) -> Option<i64> {
        match &self.inner {
            engine::Value::Reference { gen, .. } => Some(*gen),
            _ => None,
        }
    }

    /// Look up a name key in a dictionary or stream dictionary.
    fn get(&self, key: &Bound<'_, PyAny>) -> PyResult<Option<Value>> {
        let key = bytes_or_text(key, "key")?;
        Ok(self.inner.get(&key).cloned().map(Value::from_core))
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Value>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    fn __repr__(&self) -> String {
        match &self.inner {
            engine::Value::Boolean(value) => format!("Value(boolean={})", py_bool(*value)),
            engine::Value::Integer(value) => format!("Value(integer={value})"),
            engine::Value::Real(value) => format!("Value(real={value})"),
            engine::Value::Name(name) => format!("Value(name={})", byte_literal(name)),
            engine::Value::LiteralString(bytes) => {
                format!("Value(literal_string={})", byte_literal(bytes))
            }
            engine::Value::HexString(bytes) => {
                format!("Value(hex_string={})", byte_literal(bytes))
            }
            engine::Value::Null => "Value(null)".to_string(),
            engine::Value::Array(items) => format!("Value(array(len={}))", items.len()),
            engine::Value::Dictionary(entries) => {
                format!("Value(dictionary(len={}))", entries.len())
            }
            engine::Value::Stream { bytes, .. } => {
                format!("Value(stream(len={}))", bytes.len())
            }
            engine::Value::Reference { oid, gen } => {
                format!("Value(reference=({oid}, {gen}))")
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Object — a value with its object number and generation
// ---------------------------------------------------------------------------

/// A COS value wrapped with its object number and generation.
#[pyclass(name = "Object", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct Object {
    inner: engine::Object,
}

impl Object {
    fn from_core(inner: engine::Object) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl Object {
    /// A direct (non-indirect) object wrapping `value`.
    #[staticmethod]
    fn direct(value: PyRef<'_, Value>) -> Self {
        Self::from_core(engine::Object::direct(value.inner.clone()))
    }

    /// An indirect object: `value` at object number `oid`, generation `gen`.
    #[staticmethod]
    fn indirect(value: PyRef<'_, Value>, oid: i64, gen: i64) -> Self {
        Self::from_core(engine::Object::indirect(value.inner.clone(), oid, gen))
    }

    /// The wrapped COS value.
    #[getter]
    fn value(&self) -> Value {
        Value::from_core(self.inner.value.clone())
    }

    /// The object number (zero for a direct object).
    #[getter]
    fn oid(&self) -> i64 {
        self.inner.oid
    }

    /// The generation number.
    #[getter]
    fn gen(&self) -> i64 {
        self.inner.gen
    }

    /// Whether this object is indirect (`oid > 0`).
    #[getter]
    fn is_indirect(&self) -> bool {
        self.inner.is_indirect()
    }

    /// The indirect reference denoting this object.
    fn reference(&self) -> Value {
        Value::from_core(self.inner.reference())
    }

    /// Resolve a `Value(reference)` through `document`; other values pass
    /// through unchanged.
    fn deref(&self, document: PyRef<'_, Document>, value: PyRef<'_, Value>) -> Value {
        Value::from_core(self.inner.deref(document.core(), &value.inner).clone())
    }

    fn __repr__(&self) -> String {
        format!(
            "Object(oid={}, gen={}, kind='{}')",
            self.inner.oid,
            self.inner.gen,
            value_kind(&self.inner.value)
        )
    }
}

// ---------------------------------------------------------------------------
// XrefSection, XrefEntry, Linearization
// ---------------------------------------------------------------------------

/// One cross-reference entry.
#[pyclass(name = "XrefEntry", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct XrefEntry {
    inner: engine::model::XrefEntry,
}

impl XrefEntry {
    fn from_core(inner: engine::model::XrefEntry) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl XrefEntry {
    /// The object number.
    #[getter]
    fn oid(&self) -> i64 {
        self.inner.oid
    }

    /// The generation number.
    #[getter]
    fn gen(&self) -> i64 {
        self.inner.gen
    }

    /// The entry kind: `"in_use"`, `"free"` or `"compressed"`.
    #[getter]
    fn kind(&self) -> &'static str {
        match self.inner.kind {
            engine::model::XrefEntryKind::InUse { .. } => "in_use",
            engine::model::XrefEntryKind::Free { .. } => "free",
            engine::model::XrefEntryKind::Compressed { .. } => "compressed",
        }
    }

    /// The byte offset of an in-use entry.
    #[getter]
    fn offset(&self) -> Option<usize> {
        match self.inner.kind {
            engine::model::XrefEntryKind::InUse { offset } => Some(offset),
            _ => None,
        }
    }

    /// The next free object number of a free entry.
    #[getter]
    fn next_free(&self) -> Option<i64> {
        match self.inner.kind {
            engine::model::XrefEntryKind::Free { next_free } => Some(next_free),
            _ => None,
        }
    }

    /// The object stream number of a compressed entry.
    #[getter]
    fn objstm_oid(&self) -> Option<i64> {
        match self.inner.kind {
            engine::model::XrefEntryKind::Compressed { objstm_oid, .. } => Some(objstm_oid),
            _ => None,
        }
    }

    /// The index inside the object stream of a compressed entry.
    #[getter]
    fn index(&self) -> Option<i64> {
        match self.inner.kind {
            engine::model::XrefEntryKind::Compressed { index, .. } => Some(index),
            _ => None,
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "XrefEntry(oid={}, gen={}, kind='{}')",
            self.inner.oid,
            self.inner.gen,
            self.kind()
        )
    }
}

/// One cross-reference section: the entries plus the trailer that follows.
#[pyclass(name = "XrefSection", module = "eikogram_pdf")]
#[derive(Clone, Default)]
pub struct XrefSection {
    inner: engine::model::XrefSection,
}

#[pymethods]
impl XrefSection {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    /// The entries in section order.
    #[getter]
    fn entries(&self) -> Vec<XrefEntry> {
        self.inner
            .entries
            .iter()
            .copied()
            .map(XrefEntry::from_core)
            .collect()
    }

    /// Record an in-use entry.
    fn add_in_use(&mut self, oid: i64, gen: i64, offset: usize) {
        self.inner.add_in_use(oid, gen, offset);
    }

    /// Record a free entry.
    fn add_free(&mut self, oid: i64, gen: i64, next_free: i64) {
        self.inner.add_free(oid, gen, next_free);
    }

    /// Record a compressed entry.
    fn add_compressed(&mut self, oid: i64, objstm_oid: i64, index: i64) {
        self.inner.add_compressed(oid, objstm_oid, index);
    }

    /// Record one classic table row (in-use or free).
    fn add(&mut self, oid: i64, gen: i64, offset: usize, in_use: bool) {
        self.inner.add(oid, gen, offset, in_use);
    }

    /// The entry for object number `oid`, if present.
    fn entry(&self, oid: i64) -> Option<XrefEntry> {
        self.inner.entry(oid).copied().map(XrefEntry::from_core)
    }

    /// Merge entries from an earlier revision without overwriting present
    /// object numbers.
    fn merge_gaps(&mut self, earlier: PyRef<'_, XrefSection>) {
        self.inner.merge_gaps(&earlier.inner);
    }

    fn __len__(&self) -> usize {
        self.inner.entries.len()
    }

    fn __repr__(&self) -> String {
        format!("XrefSection(entries={})", self.inner.entries.len())
    }
}

/// The linearization parameters (Annex F) of a linearized file.
#[pyclass(name = "Linearization", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct Linearization {
    inner: engine::model::Linearization,
}

#[pymethods]
impl Linearization {
    /// The `/Linearized` version marker (typically "1.0").
    #[getter]
    fn version(&self) -> String {
        self.inner.version.clone()
    }

    /// `/L` — the file length in bytes.
    #[getter]
    fn file_length(&self) -> Option<i64> {
        self.inner.file_length
    }

    /// `/O` — the offset of the first page's page object.
    #[getter]
    fn first_page_offset(&self) -> Option<i64> {
        self.inner.first_page_offset
    }

    /// `/E` — the offset of the end of the first page.
    #[getter]
    fn first_page_end(&self) -> Option<i64> {
        self.inner.first_page_end
    }

    /// `/N` — the number of pages.
    #[getter]
    fn page_count(&self) -> Option<i64> {
        self.inner.page_count
    }

    /// `/T` — the offset of the first hint stream, when present.
    #[getter]
    fn hint_stream_offset(&self) -> Option<i64> {
        self.inner.hint_stream_offset
    }

    /// `/H` — the primary hint stream as `(offset, length)`.
    #[getter]
    fn primary_hint(&self) -> Option<(i64, i64)> {
        self.inner.primary_hint
    }

    fn __repr__(&self) -> String {
        format!("Linearization(version={:?})", self.inner.version)
    }
}

// ---------------------------------------------------------------------------
// Document
// ---------------------------------------------------------------------------

/// A PDF document: the object table, trailer, cross-reference section and
/// the page tree facade.
#[pyclass(name = "Document", module = "eikogram_pdf")]
#[derive(Clone)]
pub struct Document {
    inner: Arc<engine::Document>,
}

impl Document {
    fn from_core(inner: engine::Document) -> Self {
        Self {
            inner: Arc::new(inner),
        }
    }

    fn core(&self) -> &engine::Document {
        &self.inner
    }

    fn core_mut(&mut self) -> &mut engine::Document {
        Arc::make_mut(&mut self.inner)
    }
}

#[pymethods]
impl Document {
    /// An empty document.
    #[new]
    fn new() -> Self {
        Self::from_core(engine::Document::default())
    }

    /// The `%PDF-m.n` version, when known. Settable.
    #[getter]
    fn version(&self) -> Option<String> {
        self.core().version.clone()
    }

    #[setter]
    fn set_version(&mut self, value: Option<String>) {
        self.core_mut().version = value;
    }

    /// The linearization parameters, when the file is linearized.
    #[getter]
    fn linearization(&self) -> Option<Linearization> {
        self.core()
            .linearization
            .clone()
            .map(|inner| Linearization { inner })
    }

    /// The cross-reference section, when a table was read.
    #[getter]
    fn xref(&self) -> Option<XrefSection> {
        self.core().xref.clone().map(|inner| XrefSection { inner })
    }

    /// The trailer dictionary, when one was present. Settable.
    #[getter]
    fn trailer(&self) -> Option<Value> {
        self.core().trailer.clone().map(Value::from_core)
    }

    #[setter]
    fn set_trailer(&mut self, value: Option<PyRef<'_, Value>>) {
        self.core_mut().trailer = value.map(|value| value.inner.clone());
    }

    /// All indirect objects, as a `dict[int, Object]` keyed by object number.
    #[getter]
    fn objects<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let dict = PyDict::new(py);
        for (oid, object) in &self.core().objects {
            dict.set_item(*oid, Object::from_core(object.clone()))?;
        }
        Ok(dict)
    }

    /// The number of indirect objects in the table.
    fn __len__(&self) -> usize {
        self.core().objects.len()
    }

    /// The object at `(oid, gen)`, if present. Generation `0` accepts any
    /// stored generation.
    #[pyo3(signature = (oid, gen = 0))]
    fn object(&self, oid: i64, gen: i64) -> Option<Object> {
        self.core().object(oid, gen).cloned().map(Object::from_core)
    }

    /// Insert an indirect object into the object table.
    fn insert(&mut self, object: PyRef<'_, Object>) {
        self.core_mut().insert(object.inner.clone());
    }

    /// The document catalog (the trailer's `/Root`), when resolvable.
    fn catalog(&self) -> Option<Value> {
        self.core().catalog().cloned().map(Value::from_core)
    }

    /// The pages in document order.
    fn pages(&self) -> Vec<Page> {
        let document = self.inner.clone();
        (0..self.core().pages().len())
            .map(|index| Page {
                document: document.clone(),
                index,
            })
            .collect()
    }

    /// The page at zero-based `index`, if present.
    fn page(&self, index: i64) -> Option<Page> {
        let index = usize::try_from(index).ok()?;
        self.core().page(index)?;
        Some(Page {
            document: self.inner.clone(),
            index,
        })
    }

    /// Write the document information dictionary (s14.3.3) and point the
    /// trailer `/Info` at it. Returns the information dictionary's object
    /// number.
    fn set_info(&mut self, info: PyRef<'_, DocumentInfo>) -> PyResult<i64> {
        self.core_mut().set_info(&info.inner).map_err(pdf_error)
    }

    /// Set the catalog `/ViewerPreferences` dictionary (s12.2).
    fn set_viewer_preferences(
        &mut self,
        preferences: PyRef<'_, ViewerPreferences>,
    ) -> PyResult<()> {
        self.core_mut()
            .set_viewer_preferences(&preferences.inner)
            .map_err(pdf_error)
    }

    /// Set the catalog `/PageMode` entry.
    fn set_page_mode(&mut self, mode: &str) -> PyResult<()> {
        let mode = parse_page_mode(mode)?;
        self.core_mut().set_page_mode(mode).map_err(pdf_error)
    }

    /// Set the catalog `/PageLayout` entry.
    fn set_page_layout(&mut self, layout: &str) -> PyResult<()> {
        let layout = parse_page_layout(layout)?;
        self.core_mut().set_page_layout(layout).map_err(pdf_error)
    }

    /// Build the tagged structure tree (s14.7.2) for `root` and wire it
    /// into the document. Returns the `StructTreeRoot` object number.
    fn set_structure_tree(&mut self, root: PyRef<'_, StructureElement>) -> PyResult<i64> {
        self.core_mut()
            .set_structure_tree(&root.inner)
            .map_err(pdf_error)
    }

    /// Set the structure tree root's `/RoleMap`: a `dict[str, str]` or a
    /// sequence of `(str, str)` pairs.
    fn set_role_map(&mut self, tree_oid: i64, mappings: &Bound<'_, PyAny>) -> PyResult<()> {
        let pairs = string_pairs(mappings)?;
        let references: Vec<(&str, &str)> = pairs
            .iter()
            .map(|(from, to)| (from.as_str(), to.as_str()))
            .collect();
        self.core_mut()
            .set_role_map(tree_oid, &references)
            .map_err(pdf_error)
    }

    /// Set the structure tree root's `/ClassMap`: a `dict[str, Value]` or a
    /// sequence of `(str, Value)` pairs.
    fn set_class_map(&mut self, tree_oid: i64, classes: &Bound<'_, PyAny>) -> PyResult<()> {
        let pairs = value_map(classes)?;
        let references: Vec<(&str, engine::Value)> = pairs
            .iter()
            .map(|(name, value)| (name.as_str(), value.clone()))
            .collect();
        self.core_mut()
            .set_class_map(tree_oid, &references)
            .map_err(pdf_error)
    }

    /// Embed a TrueType / OpenType font on a page and encode `text` for it.
    fn embed_true_type_font(
        &mut self,
        page: usize,
        resource_name: &str,
        font_data: &Bound<'_, PyAny>,
        text: &str,
    ) -> PyResult<EmbeddedFont> {
        let font_data = bytes_or_text(font_data, "font_data")?;
        self.core_mut()
            .embed_true_type_font(page, resource_name, &font_data, text)
            .map(|inner| EmbeddedFont { inner })
            .map_err(pdf_error)
    }

    /// Embed face `face_index` of a font (a collection face, or a plain sfnt
    /// font when `face_index` is 0) on a page and encode `text` for it.
    fn embed_font_face(
        &mut self,
        page: usize,
        resource_name: &str,
        font_data: &Bound<'_, PyAny>,
        face_index: usize,
        text: &str,
    ) -> PyResult<EmbeddedFont> {
        let font_data = bytes_or_text(font_data, "font_data")?;
        self.core_mut()
            .embed_font_face(page, resource_name, &font_data, face_index, text)
            .map(|inner| EmbeddedFont { inner })
            .map_err(pdf_error)
    }

    /// Append a link annotation to a page and return its object number.
    fn add_link_annotation(
        &mut self,
        page: usize,
        link: PyRef<'_, LinkAnnotation>,
    ) -> PyResult<i64> {
        self.core_mut()
            .add_link_annotation(page, &link.inner)
            .map_err(pdf_error)
    }

    /// Set a page's `/Tabs` tab order.
    fn set_page_tab_order(&mut self, page: usize, order: &str) -> PyResult<()> {
        let order = parse_tab_order(order)?;
        self.core_mut()
            .set_page_tab_order(page, order)
            .map_err(pdf_error)
    }

    /// Register named destinations: a `dict[str, Destination]` or a sequence
    /// of `(str, Destination)` pairs. Returns the name tree's object number.
    fn set_named_destinations(&mut self, entries: &Bound<'_, PyAny>) -> PyResult<Option<i64>> {
        let pairs = destination_pairs(entries)?;
        self.core_mut()
            .set_named_destinations(&pairs)
            .map_err(pdf_error)
    }

    /// Write the document outline. Returns the outline dictionary's object
    /// number (`None` when `items` is empty).
    fn set_outline(&mut self, items: Vec<PyRef<'_, OutlineItem>>) -> PyResult<Option<i64>> {
        let items: Vec<engine::navigation::OutlineItem> =
            items.iter().map(|item| item.inner.clone()).collect();
        self.core_mut().set_outline(&items).map_err(pdf_error)
    }

    /// Set the catalog `/PageLabels` number tree from label ranges.
    fn set_page_labels(&mut self, ranges: Vec<PyRef<'_, PageLabelRange>>) -> PyResult<()> {
        let ranges: Vec<engine::navigation::PageLabelRange> =
            ranges.iter().map(|range| range.inner.clone()).collect();
        self.core_mut().set_page_labels(&ranges).map_err(pdf_error)
    }

    /// Project the first page through the eikogram projection contract:
    /// returns the drawing when faithful, raises `ProjectionError` with the
    /// loss report otherwise.
    fn to_drawing(&self) -> PyResult<Drawing> {
        let projected =
            engine::eikogram::document_to_drawing(self.core()).map_err(projection_error)?;
        if projected.loss.is_faithful() {
            Ok(Drawing {
                inner: projected.drawing,
            })
        } else {
            Err(projection_error(projected.loss))
        }
    }

    /// Lower a drawing into a one-page document through the eikogram
    /// projection contract: returns the document when faithful, raises
    /// `ProjectionError` with the loss report otherwise.
    #[staticmethod]
    fn from_drawing(drawing: PyRef<'_, Drawing>) -> PyResult<Document> {
        let lowered =
            engine::eikogram::drawing_to_document(&drawing.inner).map_err(projection_error)?;
        if lowered.loss.is_faithful() {
            Ok(Document::from_core(lowered.document))
        } else {
            Err(projection_error(lowered.loss))
        }
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Document>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    fn __repr__(&self) -> String {
        format!(
            "Document(version={}, objects={}, pages={})",
            py_option(&self.core().version),
            self.core().objects.len(),
            self.core().pages().len()
        )
    }
}

// ---------------------------------------------------------------------------
// Page
// ---------------------------------------------------------------------------

/// A view of one page of a document.
#[pyclass(name = "Page", module = "eikogram_pdf", frozen)]
pub struct Page {
    document: Arc<engine::Document>,
    index: usize,
}

impl Page {
    fn view(&self) -> Option<engine::Page<'_>> {
        self.document.page(self.index)
    }
}

#[pymethods]
impl Page {
    /// The page's zero-based position in document order.
    #[getter]
    fn index(&self) -> usize {
        self.index
    }

    /// The page dictionary's object number, when it is an indirect object.
    #[getter]
    fn oid(&self) -> Option<i64> {
        self.view().and_then(|page| page.oid())
    }

    /// The owning document.
    #[getter]
    fn document(&self) -> Document {
        Document {
            inner: self.document.clone(),
        }
    }

    /// The page dictionary.
    #[getter]
    fn dict(&self) -> Value {
        Value::from_core(
            self.view()
                .map(|page| page.dict().clone())
                .unwrap_or(engine::Value::Null),
        )
    }

    /// The inherited `/MediaBox` as `[llx, lly, urx, ury]`, when declared.
    #[getter]
    fn media_box(&self) -> Option<[f64; 4]> {
        self.view().and_then(|page| page.media_box())
    }

    /// The inherited `/CropBox` as `[llx, lly, urx, ury]`, when declared.
    #[getter]
    fn crop_box(&self) -> Option<[f64; 4]> {
        self.view().and_then(|page| page.crop_box())
    }

    /// The inherited `/Rotate` value in degrees clockwise (0 when absent).
    #[getter]
    fn rotate(&self) -> i64 {
        self.view().map(|page| page.rotate()).unwrap_or(0)
    }

    /// The inherited `/Resources` dictionary, when present.
    #[getter]
    fn resources(&self) -> Option<Value> {
        self.view()
            .and_then(|page| page.resources().cloned())
            .map(Value::from_core)
    }

    /// The page's content-stream objects, resolved and in order.
    fn content_streams(&self) -> Vec<Value> {
        match self.view() {
            Some(page) => page
                .content_streams()
                .into_iter()
                .cloned()
                .map(Value::from_core)
                .collect(),
            None => Vec::new(),
        }
    }

    /// The concatenated, filter-decoded content-stream bytes.
    fn content_bytes(&self) -> PyResult<Vec<u8>> {
        let page = self
            .view()
            .ok_or_else(|| PdfError::new_err("the page no longer exists in its document"))?;
        page.content_bytes().map_err(pdf_error)
    }

    /// Resolve an entry in one category of the page resources (`Font`,
    /// `XObject`, `ColorSpace`, `ExtGState`, ...).
    fn resource(
        &self,
        category: &Bound<'_, PyAny>,
        name: &Bound<'_, PyAny>,
    ) -> PyResult<Option<Value>> {
        let category = bytes_or_text(category, "category")?;
        let name = bytes_or_text(name, "name")?;
        Ok(self
            .view()
            .and_then(|page| page.resource(&category, &name).cloned())
            .map(Value::from_core))
    }

    /// A font resource by name.
    fn font(&self, name: &Bound<'_, PyAny>) -> PyResult<Option<Value>> {
        let name = bytes_or_text(name, "name")?;
        Ok(self
            .view()
            .and_then(|page| page.font(&name).cloned())
            .map(Value::from_core))
    }

    /// An XObject resource by name.
    fn xobject(&self, name: &Bound<'_, PyAny>) -> PyResult<Option<Value>> {
        let name = bytes_or_text(name, "name")?;
        Ok(self
            .view()
            .and_then(|page| page.xobject(&name).cloned())
            .map(Value::from_core))
    }

    /// A colour-space resource by name.
    fn color_space(&self, name: &Bound<'_, PyAny>) -> PyResult<Option<Value>> {
        let name = bytes_or_text(name, "name")?;
        Ok(self
            .view()
            .and_then(|page| page.color_space(&name).cloned())
            .map(Value::from_core))
    }

    /// An extended graphics-state resource by name.
    fn ext_gstate(&self, name: &Bound<'_, PyAny>) -> PyResult<Option<Value>> {
        let name = bytes_or_text(name, "name")?;
        Ok(self
            .view()
            .and_then(|page| page.ext_gstate(&name).cloned())
            .map(Value::from_core))
    }

    /// Project this page through the eikogram projection contract: returns
    /// the drawing when faithful, raises `ProjectionError` with the loss
    /// report otherwise.
    fn to_drawing(&self) -> PyResult<Drawing> {
        let Some(inner_page) = self.view() else {
            return Err(projection_error(::eikogram::LossReport::loss(
                "no-page",
                "the page no longer exists in its document",
            )));
        };
        let projected = engine::eikogram::page_to_drawing(&inner_page).map_err(projection_error)?;
        if projected.loss.is_faithful() {
            Ok(Drawing {
                inner: projected.drawing,
            })
        } else {
            Err(projection_error(projected.loss))
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "Page(index={}, oid={}, media_box={})",
            self.index,
            py_option(&self.oid()),
            py_option(&self.media_box())
        )
    }
}

// ---------------------------------------------------------------------------
// Content stream operators
// ---------------------------------------------------------------------------

/// One content-stream operator invocation: the operator keyword plus the
/// operands that preceded it.
#[pyclass(name = "Operation", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct Operation {
    inner: engine::content::Operation,
}

#[pymethods]
impl Operation {
    /// Always `"operator"`.
    #[getter]
    fn kind(&self) -> &'static str {
        "operator"
    }

    /// The operator keyword, e.g. `b"Tj"`, `b"f*"`, `b"'"`.
    #[getter]
    fn operator(&self) -> Vec<u8> {
        self.inner.operator.clone()
    }

    /// The operands, in source order.
    #[getter]
    fn operands(&self) -> Vec<Value> {
        self.inner
            .operands
            .iter()
            .cloned()
            .map(Value::from_core)
            .collect()
    }

    /// The byte offset of the operator keyword in the content stream.
    #[getter]
    fn position(&self) -> usize {
        self.inner.position
    }

    fn __repr__(&self) -> String {
        format!(
            "Operation(operator={}, operands={}, position={})",
            byte_literal(&self.inner.operator),
            self.inner.operands.len(),
            self.inner.position
        )
    }
}

/// One `BI ... ID ... EI` inline image: the expanded header entries and the
/// raw payload.
#[pyclass(name = "InlineImage", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct InlineImage {
    inner: engine::content::InlineImage,
}

#[pymethods]
impl InlineImage {
    /// Always `"inline_image"`.
    #[getter]
    fn kind(&self) -> &'static str {
        "inline_image"
    }

    /// The header entries with the standard abbreviated keys expanded, in
    /// source order, as `(key, value)` pairs.
    #[getter]
    fn header(&self) -> Vec<(Vec<u8>, Value)> {
        self.inner
            .header
            .iter()
            .map(|(key, value)| (key.clone(), Value::from_core(value.clone())))
            .collect()
    }

    /// The raw image payload between `ID` and `EI`.
    #[getter]
    fn data(&self) -> Vec<u8> {
        self.inner.data.clone()
    }

    fn __repr__(&self) -> String {
        format!(
            "InlineImage(header_keys={}, data_len={})",
            self.inner.header.len(),
            self.inner.data.len()
        )
    }
}

// ---------------------------------------------------------------------------
// Free functions: reading, serialization, content
// ---------------------------------------------------------------------------

/// Parse a complete PDF byte structure.
#[pyfunction]
fn parse(input: &Bound<'_, PyAny>) -> PyResult<Document> {
    let data = bytes_or_text(input, "input")?;
    engine::parse(&data)
        .map(Document::from_core)
        .map_err(pdf_error)
}

/// Parse a PDF, supplying a password for encrypted documents.
#[pyfunction]
fn parse_with_password(
    input: &Bound<'_, PyAny>,
    password: &Bound<'_, PyAny>,
) -> PyResult<Document> {
    let data = bytes_or_text(input, "input")?;
    let password = bytes_or_text(password, "password")?;
    engine::parse_with_password(&data, &password)
        .map(Document::from_core)
        .map_err(pdf_error)
}

/// Parse a PDF, falling back to a scan-based cross-reference rebuild when
/// the strict reader rejects the file.
#[pyfunction]
fn parse_recovering(input: &Bound<'_, PyAny>) -> PyResult<Document> {
    let data = bytes_or_text(input, "input")?;
    engine::parse_recovering(&data)
        .map(Document::from_core)
        .map_err(pdf_error)
}

/// Assemble file bytes back from a parsed document.
#[pyfunction]
fn to_bytes(document: PyRef<'_, Document>) -> Vec<u8> {
    engine::to_bytes(document.core())
}

/// Serialize a COS value to bytes.
#[pyfunction]
fn serialize(value: PyRef<'_, Value>) -> PyResult<Vec<u8>> {
    engine::serialize(&value.inner).map_err(pdf_error)
}

/// Serialize one indirect object (`oid gen obj ... endobj`) to bytes.
#[pyfunction]
fn serialize_indirect(object: PyRef<'_, Object>) -> Vec<u8> {
    engine::serialize_indirect(&object.inner)
}

/// Parse a content stream into operator invocations and inline images.
///
/// Each result is an `Operation` or an `InlineImage`.
#[pyfunction]
fn parse_content<'py>(py: Python<'py>, input: &Bound<'py, PyAny>) -> PyResult<Vec<Py<PyAny>>> {
    let data = bytes_or_text(input, "input")?;
    let items = engine::parse_content(&data).map_err(pdf_error)?;
    let mut out: Vec<Py<PyAny>> = Vec::with_capacity(items.len());
    for item in items {
        match item {
            engine::content::ContentItem::Operator(operation) => {
                out.push(Py::new(py, Operation { inner: operation })?.into_any());
            }
            engine::content::ContentItem::InlineImage(image) => {
                out.push(Py::new(py, InlineImage { inner: image })?.into_any());
            }
        }
    }
    Ok(out)
}

/// Encode a PDF name (s7.3.5) to its wire bytes: a leading `/` plus `#xx`
/// escapes. Accepts `bytes` or `str`.
#[pyfunction]
fn encode_name(raw: &Bound<'_, PyAny>) -> PyResult<Vec<u8>> {
    Ok(engine::encode_name(&bytes_or_text(raw, "raw")?))
}

/// Decode PDF name wire bytes (with or without the leading slash) to the
/// decoded name. Accepts `bytes` or `str`.
#[pyfunction]
fn decode_name(raw: &Bound<'_, PyAny>) -> PyResult<Vec<u8>> {
    Ok(engine::decode_name(&bytes_or_text(raw, "raw")?))
}

/// A text string (s7.9.2.2): a literal string for ASCII, UTF-16BE with a
/// byte order mark otherwise.
#[pyfunction]
fn text_string(text: &str) -> Value {
    Value::from_core(engine::navigation::text_string(text))
}

/// Decode a stream's bytes through its filter pipeline.
///
/// `dictionary` is a `Value` dictionary/stream, a Python `dict` (str/bytes
/// keys) or a sequence of `(Value, Value)` pairs.
#[pyfunction]
fn decode_stream(dictionary: &Bound<'_, PyAny>, data: &Bound<'_, PyAny>) -> PyResult<Vec<u8>> {
    let entries = dictionary_entries(dictionary)?;
    let bytes = bytes_or_text(data, "data")?;
    engine::filters::decode_stream(&entries, &bytes).map_err(pdf_error)
}

// ---------------------------------------------------------------------------
// Writer
// ---------------------------------------------------------------------------

/// What a written file declares conformance to. The declarations can be
/// combined: one PDF may be PDF/A-4 and PDF/UA-2 and WTPDF at once.
#[pyclass(name = "Conformance", module = "eikogram_pdf")]
#[derive(Clone)]
pub struct Conformance {
    pdfa4: Option<engine::writer::PdfA4Level>,
    pdfua2: bool,
    wtpdf: Option<engine::writer::WtpdfLevel>,
    lang: String,
}

impl Conformance {
    fn to_core(&self) -> engine::writer::Conformance {
        let lang: &'static str = Box::leak(self.lang.clone().into_boxed_str());
        engine::writer::Conformance {
            pdfa4: self.pdfa4,
            pdfua2: self.pdfua2,
            wtpdf: self.wtpdf,
            lang,
        }
    }
}

#[pymethods]
impl Conformance {
    /// `pdfa4`: `"basic"`, `"engineering"`, `"file_attachments"` or `None`.
    /// `wtpdf`: `"reuse"`, `"accessibility"` or `None`. `lang` is the
    /// document's default natural language (default `"en"`).
    #[new]
    #[pyo3(signature = (pdfa4 = None, pdfua2 = false, wtpdf = None, lang = None))]
    fn new(
        pdfa4: Option<String>,
        pdfua2: bool,
        wtpdf: Option<String>,
        lang: Option<String>,
    ) -> PyResult<Self> {
        Ok(Self {
            pdfa4: pdfa4.as_deref().map(parse_pdfa4_level).transpose()?,
            pdfua2,
            wtpdf: wtpdf.as_deref().map(parse_wtpdf_level).transpose()?,
            lang: lang.unwrap_or_else(|| "en".to_string()),
        })
    }

    /// The declared PDF/A-4 level, if any.
    #[getter]
    fn pdfa4(&self) -> Option<&'static str> {
        self.pdfa4.map(pdfa4_level_name)
    }

    #[setter]
    fn set_pdfa4(&mut self, value: Option<String>) -> PyResult<()> {
        self.pdfa4 = value.as_deref().map(parse_pdfa4_level).transpose()?;
        Ok(())
    }

    /// Whether PDF/UA-2 is declared.
    #[getter]
    fn pdfua2(&self) -> bool {
        self.pdfua2
    }

    #[setter]
    fn set_pdfua2(&mut self, value: bool) {
        self.pdfua2 = value;
    }

    /// The declared WTPDF level, if any.
    #[getter]
    fn wtpdf(&self) -> Option<&'static str> {
        self.wtpdf.map(wtpdf_level_name)
    }

    #[setter]
    fn set_wtpdf(&mut self, value: Option<String>) -> PyResult<()> {
        self.wtpdf = value.as_deref().map(parse_wtpdf_level).transpose()?;
        Ok(())
    }

    /// The document's default natural language.
    #[getter]
    fn lang(&self) -> String {
        self.lang.clone()
    }

    #[setter]
    fn set_lang(&mut self, value: String) {
        self.lang = value;
    }

    fn __repr__(&self) -> String {
        format!(
            "Conformance(pdfa4={}, pdfua2={}, wtpdf={}, lang={:?})",
            py_option(&self.pdfa4()),
            py_bool(self.pdfua2),
            py_option(&self.wtpdf()),
            self.lang
        )
    }
}

/// Options for writing a PDF 2.0 standard-security-handler encrypted file
/// (V 5, R 6, AES-256).
#[pyclass(name = "EncryptionOptions", module = "eikogram_pdf")]
#[derive(Clone)]
pub struct EncryptionOptions {
    inner: engine::EncryptionOptions,
}

#[pymethods]
impl EncryptionOptions {
    /// `user_password` and `owner_password` accept `bytes` or `str`.
    /// `permissions` is the `/P` access-permission value (default `-4`,
    /// allowing everything); `encrypt_metadata` defaults to `True`.
    #[new]
    #[pyo3(signature = (user_password = None, owner_password = None, permissions = -4, encrypt_metadata = true))]
    fn new(
        user_password: Option<&Bound<'_, PyAny>>,
        owner_password: Option<&Bound<'_, PyAny>>,
        permissions: i32,
        encrypt_metadata: bool,
    ) -> PyResult<Self> {
        let user_password = match user_password {
            Some(value) => bytes_or_text(value, "user_password")?,
            None => Vec::new(),
        };
        let owner_password = match owner_password {
            Some(value) => bytes_or_text(value, "owner_password")?,
            None => Vec::new(),
        };
        Ok(Self {
            inner: engine::EncryptionOptions {
                user_password,
                owner_password,
                permissions,
                encrypt_metadata,
            },
        })
    }

    /// The user (open) password; empty for no user password.
    #[getter]
    fn user_password(&self) -> Vec<u8> {
        self.inner.user_password.clone()
    }

    #[setter]
    fn set_user_password(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.inner.user_password = bytes_or_text(value, "user_password")?;
        Ok(())
    }

    /// The owner password; empty falls back to the user password.
    #[getter]
    fn owner_password(&self) -> Vec<u8> {
        self.inner.owner_password.clone()
    }

    #[setter]
    fn set_owner_password(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.inner.owner_password = bytes_or_text(value, "owner_password")?;
        Ok(())
    }

    /// The `/P` access-permission flags.
    #[getter]
    fn permissions(&self) -> i32 {
        self.inner.permissions
    }

    #[setter]
    fn set_permissions(&mut self, value: i32) {
        self.inner.permissions = value;
    }

    /// Whether the document-level metadata stream is encrypted.
    #[getter]
    fn encrypt_metadata(&self) -> bool {
        self.inner.encrypt_metadata
    }

    #[setter]
    fn set_encrypt_metadata(&mut self, value: bool) {
        self.inner.encrypt_metadata = value;
    }

    fn __repr__(&self) -> String {
        format!(
            "EncryptionOptions(permissions={}, encrypt_metadata={})",
            self.inner.permissions,
            py_bool(self.inner.encrypt_metadata)
        )
    }
}

/// Write `document` as deterministic PDF bytes.
#[pyfunction]
fn write(document: PyRef<'_, Document>) -> PyResult<Vec<u8>> {
    engine::writer::write(document.core()).map_err(pdf_error)
}

/// Write `document` as a PDF 2.0 file encrypted with AES-256 (V 5, R 6).
#[pyfunction]
fn write_encrypted(
    document: PyRef<'_, Document>,
    options: PyRef<'_, EncryptionOptions>,
) -> PyResult<Vec<u8>> {
    engine::writer::write_encrypted(document.core(), &options.inner).map_err(pdf_error)
}

/// Write `document` declaring the given conformance.
#[pyfunction]
fn write_conforming(
    document: PyRef<'_, Document>,
    conformance: PyRef<'_, Conformance>,
) -> PyResult<Vec<u8>> {
    engine::writer::write_conforming(document.core(), conformance.to_core()).map_err(pdf_error)
}

/// Write `document` as a PDF/A-4 file (`"basic"`, `"engineering"` or
/// `"file_attachments"`).
#[pyfunction]
#[pyo3(signature = (document, level = "basic"))]
fn write_pdfa4(document: PyRef<'_, Document>, level: &str) -> PyResult<Vec<u8>> {
    let level = parse_pdfa4_level(level)?;
    engine::writer::write_pdfa4(document.core(), level).map_err(pdf_error)
}

/// Write `document` as a PDF/UA-2 file.
#[pyfunction]
fn write_pdfua2(document: PyRef<'_, Document>) -> PyResult<Vec<u8>> {
    engine::writer::write_pdfua2(document.core()).map_err(pdf_error)
}

/// Write `document` as a WTPDF 1.0 file (`"reuse"` or `"accessibility"`).
#[pyfunction]
fn write_wtpdf(document: PyRef<'_, Document>, level: &str) -> PyResult<Vec<u8>> {
    let level = parse_wtpdf_level(level)?;
    engine::writer::write_wtpdf(document.core(), level).map_err(pdf_error)
}

/// Append an incremental update for `document` to the original file bytes.
#[pyfunction]
fn write_incremental(
    original: &Bound<'_, PyAny>,
    document: PyRef<'_, Document>,
) -> PyResult<Vec<u8>> {
    let original = bytes_or_text(original, "original")?;
    engine::writer::write_incremental(&original, document.core()).map_err(pdf_error)
}

/// Write `document` as a linearized PDF file.
#[pyfunction]
fn write_linearized(document: PyRef<'_, Document>) -> PyResult<Vec<u8>> {
    engine::writer::write_linearized(document.core()).map_err(pdf_error)
}

// ---------------------------------------------------------------------------
// Metadata: DocumentInfo, ViewerPreferences
// ---------------------------------------------------------------------------

/// The document information dictionary (s14.3.3, Table 349).
#[pyclass(name = "DocumentInfo", module = "eikogram_pdf")]
#[derive(Clone, Default)]
pub struct DocumentInfo {
    inner: engine::metadata::DocumentInfo,
}

#[pymethods]
impl DocumentInfo {
    #[new]
    #[pyo3(signature = (title = None, author = None, subject = None, keywords = None, creator = None, producer = None, creation_date = None, mod_date = None, trapped = None))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        title: Option<String>,
        author: Option<String>,
        subject: Option<String>,
        keywords: Option<String>,
        creator: Option<String>,
        producer: Option<String>,
        creation_date: Option<String>,
        mod_date: Option<String>,
        trapped: Option<String>,
    ) -> PyResult<Self> {
        let trapped = match trapped {
            Some(value) => Some(parse_trapped(&value)?),
            None => None,
        };
        Ok(Self {
            inner: engine::metadata::DocumentInfo {
                title,
                author,
                subject,
                keywords,
                creator,
                producer,
                creation_date,
                mod_date,
                trapped,
            },
        })
    }

    /// `/Title` — the document title.
    #[getter]
    fn title(&self) -> Option<String> {
        self.inner.title.clone()
    }

    #[setter]
    fn set_title(&mut self, value: Option<String>) {
        self.inner.title = value;
    }

    /// `/Author` — the person who created the document.
    #[getter]
    fn author(&self) -> Option<String> {
        self.inner.author.clone()
    }

    #[setter]
    fn set_author(&mut self, value: Option<String>) {
        self.inner.author = value;
    }

    /// `/Subject` — the subject of the document.
    #[getter]
    fn subject(&self) -> Option<String> {
        self.inner.subject.clone()
    }

    #[setter]
    fn set_subject(&mut self, value: Option<String>) {
        self.inner.subject = value;
    }

    /// `/Keywords` — keywords associated with the document.
    #[getter]
    fn keywords(&self) -> Option<String> {
        self.inner.keywords.clone()
    }

    #[setter]
    fn set_keywords(&mut self, value: Option<String>) {
        self.inner.keywords = value;
    }

    /// `/Creator` — the application that created the original document.
    #[getter]
    fn creator(&self) -> Option<String> {
        self.inner.creator.clone()
    }

    #[setter]
    fn set_creator(&mut self, value: Option<String>) {
        self.inner.creator = value;
    }

    /// `/Producer` — the application that converted it to PDF.
    #[getter]
    fn producer(&self) -> Option<String> {
        self.inner.producer.clone()
    }

    #[setter]
    fn set_producer(&mut self, value: Option<String>) {
        self.inner.producer = value;
    }

    /// `/CreationDate` — a PDF date string.
    #[getter]
    fn creation_date(&self) -> Option<String> {
        self.inner.creation_date.clone()
    }

    #[setter]
    fn set_creation_date(&mut self, value: Option<String>) {
        self.inner.creation_date = value;
    }

    /// `/ModDate` — a PDF date string.
    #[getter]
    fn mod_date(&self) -> Option<String> {
        self.inner.mod_date.clone()
    }

    #[setter]
    fn set_mod_date(&mut self, value: Option<String>) {
        self.inner.mod_date = value;
    }

    /// `/Trapped` — `"true"`, `"false"` or `"unknown"`.
    #[getter]
    fn trapped(&self) -> Option<&'static str> {
        self.inner.trapped.map(trapped_name)
    }

    #[setter]
    fn set_trapped(&mut self, value: Option<String>) -> PyResult<()> {
        self.inner.trapped = match value {
            Some(value) => Some(parse_trapped(&value)?),
            None => None,
        };
        Ok(())
    }

    fn __repr__(&self) -> String {
        format!("DocumentInfo(title={})", py_option(&self.inner.title))
    }
}

/// The viewer preferences dictionary (s12.2, Table 147). Every field is
/// optional; `None` leaves the entry out.
#[pyclass(name = "ViewerPreferences", module = "eikogram_pdf")]
#[derive(Clone, Default)]
pub struct ViewerPreferences {
    inner: engine::metadata::ViewerPreferences,
}

#[pymethods]
impl ViewerPreferences {
    #[new]
    #[pyo3(signature = (
        hide_toolbar = None,
        hide_menubar = None,
        hide_window_ui = None,
        fit_window = None,
        center_window = None,
        display_doc_title = None,
        non_full_screen_page_mode = None,
        direction = None,
        print_scaling = None,
        duplex = None,
        pick_tray_by_pdf_size = None,
        print_page_range = None,
        num_copies = None
    ))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        hide_toolbar: Option<bool>,
        hide_menubar: Option<bool>,
        hide_window_ui: Option<bool>,
        fit_window: Option<bool>,
        center_window: Option<bool>,
        display_doc_title: Option<bool>,
        non_full_screen_page_mode: Option<String>,
        direction: Option<String>,
        print_scaling: Option<String>,
        duplex: Option<String>,
        pick_tray_by_pdf_size: Option<bool>,
        print_page_range: Option<Vec<(i64, i64)>>,
        num_copies: Option<i64>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: engine::metadata::ViewerPreferences {
                hide_toolbar,
                hide_menubar,
                hide_window_ui,
                fit_window,
                center_window,
                display_doc_title,
                non_full_screen_page_mode: non_full_screen_page_mode
                    .as_deref()
                    .map(parse_page_mode)
                    .transpose()?,
                direction: direction.as_deref().map(parse_direction).transpose()?,
                print_scaling: print_scaling
                    .as_deref()
                    .map(parse_print_scaling)
                    .transpose()?,
                duplex: duplex.as_deref().map(parse_duplex).transpose()?,
                pick_tray_by_pdf_size,
                print_page_range,
                num_copies,
            },
        })
    }

    /// The current dictionary as a `Value(dictionary)`.
    fn to_value(&self) -> Value {
        Value::from_core(self.inner.to_value())
    }

    /// `/HideToolbar`.
    #[getter]
    fn hide_toolbar(&self) -> Option<bool> {
        self.inner.hide_toolbar
    }

    #[setter]
    fn set_hide_toolbar(&mut self, value: Option<bool>) {
        self.inner.hide_toolbar = value;
    }

    /// `/HideMenubar`.
    #[getter]
    fn hide_menubar(&self) -> Option<bool> {
        self.inner.hide_menubar
    }

    #[setter]
    fn set_hide_menubar(&mut self, value: Option<bool>) {
        self.inner.hide_menubar = value;
    }

    /// `/HideWindowUI`.
    #[getter]
    fn hide_window_ui(&self) -> Option<bool> {
        self.inner.hide_window_ui
    }

    #[setter]
    fn set_hide_window_ui(&mut self, value: Option<bool>) {
        self.inner.hide_window_ui = value;
    }

    /// `/FitWindow`.
    #[getter]
    fn fit_window(&self) -> Option<bool> {
        self.inner.fit_window
    }

    #[setter]
    fn set_fit_window(&mut self, value: Option<bool>) {
        self.inner.fit_window = value;
    }

    /// `/CenterWindow`.
    #[getter]
    fn center_window(&self) -> Option<bool> {
        self.inner.center_window
    }

    #[setter]
    fn set_center_window(&mut self, value: Option<bool>) {
        self.inner.center_window = value;
    }

    /// `/DisplayDocTitle`.
    #[getter]
    fn display_doc_title(&self) -> Option<bool> {
        self.inner.display_doc_title
    }

    #[setter]
    fn set_display_doc_title(&mut self, value: Option<bool>) {
        self.inner.display_doc_title = value;
    }

    /// `/NonFullScreenPageMode` — the page mode on leaving full screen.
    #[getter]
    fn non_full_screen_page_mode(&self) -> Option<&'static str> {
        self.inner.non_full_screen_page_mode.map(page_mode_name)
    }

    #[setter]
    fn set_non_full_screen_page_mode(&mut self, value: Option<String>) -> PyResult<()> {
        self.inner.non_full_screen_page_mode = value.as_deref().map(parse_page_mode).transpose()?;
        Ok(())
    }

    /// `/Direction` — the predominant reading direction.
    #[getter]
    fn direction(&self) -> Option<&'static str> {
        self.inner.direction.map(direction_name)
    }

    #[setter]
    fn set_direction(&mut self, value: Option<String>) -> PyResult<()> {
        self.inner.direction = value.as_deref().map(parse_direction).transpose()?;
        Ok(())
    }

    /// `/PrintScaling` — the print dialogue's page scaling.
    #[getter]
    fn print_scaling(&self) -> Option<&'static str> {
        self.inner.print_scaling.map(print_scaling_name)
    }

    #[setter]
    fn set_print_scaling(&mut self, value: Option<String>) -> PyResult<()> {
        self.inner.print_scaling = value.as_deref().map(parse_print_scaling).transpose()?;
        Ok(())
    }

    /// `/Duplex` — the paper handling option.
    #[getter]
    fn duplex(&self) -> Option<&'static str> {
        self.inner.duplex.map(duplex_name)
    }

    #[setter]
    fn set_duplex(&mut self, value: Option<String>) -> PyResult<()> {
        self.inner.duplex = value.as_deref().map(parse_duplex).transpose()?;
        Ok(())
    }

    /// `/PickTrayByPDFSize`.
    #[getter]
    fn pick_tray_by_pdf_size(&self) -> Option<bool> {
        self.inner.pick_tray_by_pdf_size
    }

    #[setter]
    fn set_pick_tray_by_pdf_size(&mut self, value: Option<bool>) {
        self.inner.pick_tray_by_pdf_size = value;
    }

    /// `/PrintPageRange` — 1-based page ranges as `(first, last)` pairs.
    #[getter]
    fn print_page_range(&self) -> Option<Vec<(i64, i64)>> {
        self.inner.print_page_range.clone()
    }

    #[setter]
    fn set_print_page_range(&mut self, value: Option<Vec<(i64, i64)>>) {
        self.inner.print_page_range = value;
    }

    /// `/NumCopies` — the number of copies to print.
    #[getter]
    fn num_copies(&self) -> Option<i64> {
        self.inner.num_copies
    }

    #[setter]
    fn set_num_copies(&mut self, value: Option<i64>) {
        self.inner.num_copies = value;
    }

    fn __repr__(&self) -> String {
        "ViewerPreferences(...)".to_string()
    }
}

// ---------------------------------------------------------------------------
// Tagged structure (s14.7)
// ---------------------------------------------------------------------------

/// One child of a structure element (`/K`): an MCID, a nested element or a
/// tagged annotation.
#[pyclass(name = "StructureChild", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct StructureChild {
    inner: engine::structure::StructureChild,
}

#[pymethods]
impl StructureChild {
    /// `"mcid"`, `"element"` or `"annotation"`.
    #[getter]
    fn kind(&self) -> &'static str {
        match &self.inner {
            engine::structure::StructureChild::Mcid(_) => "mcid",
            engine::structure::StructureChild::Element(_) => "element",
            engine::structure::StructureChild::Annotation(_) => "annotation",
        }
    }

    /// The marked-content id, when this is an MCID child.
    #[getter]
    fn mcid(&self) -> Option<i64> {
        match &self.inner {
            engine::structure::StructureChild::Mcid(mcid) => Some(*mcid),
            _ => None,
        }
    }

    /// The nested element, when this is an element child.
    #[getter]
    fn element(&self) -> Option<StructureElement> {
        match &self.inner {
            engine::structure::StructureChild::Element(element) => Some(StructureElement {
                inner: element.as_ref().clone(),
            }),
            _ => None,
        }
    }

    /// The tagged annotation's object number, when this is an annotation child.
    #[getter]
    fn annotation_oid(&self) -> Option<i64> {
        match &self.inner {
            engine::structure::StructureChild::Annotation(oid) => Some(*oid),
            _ => None,
        }
    }

    fn __repr__(&self) -> String {
        format!("StructureChild(kind='{}')", self.kind())
    }
}

/// One structure element dictionary (s14.7.2, Table 355).
///
/// The `with_*` methods return a new element (mirroring the consuming
/// builder of the Rust API).
#[pyclass(name = "StructureElement", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct StructureElement {
    inner: engine::structure::StructureElement,
}

impl StructureElement {
    fn from_core(inner: engine::structure::StructureElement) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl StructureElement {
    /// An element of structure type `role` in the PDF 2.0 standard
    /// structure namespace.
    #[new]
    fn new(role: &str) -> Self {
        Self::from_core(engine::structure::StructureElement::new(role))
    }

    /// An element of structure type `role` in the MathML 3.0 namespace.
    #[staticmethod]
    fn mathml(role: &str) -> Self {
        Self::from_core(engine::structure::StructureElement::mathml(role))
    }

    /// Set the zero-based page of the element's marked content.
    fn with_page(&self, page: usize) -> Self {
        Self::from_core(self.inner.clone().with_page(page))
    }

    /// Append marked content with this MCID on the element's page.
    fn with_mcid(&self, mcid: i64) -> Self {
        Self::from_core(self.inner.clone().with_mcid(mcid))
    }

    /// Append a nested structure element.
    fn with_child(&self, child: PyRef<'_, StructureElement>) -> Self {
        Self::from_core(self.inner.clone().with_child(child.inner.clone()))
    }

    /// Append a tagged annotation (`/OBJR`).
    fn with_annotation(&self, annotation_oid: i64) -> Self {
        Self::from_core(self.inner.clone().with_annotation(annotation_oid))
    }

    /// Append a `/Ref` to another element, by its pre-order index.
    fn with_ref(&self, index: usize) -> Self {
        Self::from_core(self.inner.clone().with_ref(index))
    }

    /// Set `/Alt`.
    fn with_alt(&self, alt: &str) -> Self {
        Self::from_core(self.inner.clone().with_alt(alt))
    }

    /// Set `/ActualText`.
    fn with_actual_text(&self, actual_text: &str) -> Self {
        Self::from_core(self.inner.clone().with_actual_text(actual_text))
    }

    /// Set `/Lang`.
    fn with_lang(&self, lang: &str) -> Self {
        Self::from_core(self.inner.clone().with_lang(lang))
    }

    /// Append a class name (`/C`).
    fn with_class(&self, class: &str) -> Self {
        Self::from_core(self.inner.clone().with_class(class))
    }

    /// Set `/A` — an attribute dictionary (or array of dictionaries).
    fn with_attributes(&self, attributes: PyRef<'_, Value>) -> Self {
        Self::from_core(self.inner.clone().with_attributes(attributes.inner.clone()))
    }

    /// `/S` — the structure type (`Document`, `Sect`, `P`, `H1`, ...).
    #[getter]
    fn role(&self) -> String {
        self.inner.role.clone()
    }

    /// Whether the element is in the MathML 3.0 namespace.
    #[getter]
    fn is_mathml(&self) -> bool {
        self.inner.mathml
    }

    /// The zero-based page of the element's marked content.
    #[getter]
    fn page(&self) -> Option<usize> {
        self.inner.page
    }

    /// The children in content order.
    #[getter]
    fn children(&self) -> Vec<StructureChild> {
        self.inner
            .children
            .iter()
            .cloned()
            .map(|inner| StructureChild { inner })
            .collect()
    }

    /// The `/Ref` indices (pre-order positions in the tree).
    #[getter]
    fn refs(&self) -> Vec<usize> {
        self.inner.refs.clone()
    }

    /// `/Alt` — the alternate description.
    #[getter]
    fn alt(&self) -> Option<String> {
        self.inner.alt.clone()
    }

    /// `/ActualText` — the replacement text.
    #[getter]
    fn actual_text(&self) -> Option<String> {
        self.inner.actual_text.clone()
    }

    /// `/Lang` — the natural language.
    #[getter]
    fn lang(&self) -> Option<String> {
        self.inner.lang.clone()
    }

    /// `/C` — the class names.
    #[getter]
    fn classes(&self) -> Vec<String> {
        self.inner.classes.clone()
    }

    /// `/A` — the attribute dictionary (or array), when set.
    #[getter]
    fn attributes(&self) -> Option<Value> {
        self.inner.attributes.clone().map(Value::from_core)
    }

    fn __repr__(&self) -> String {
        format!(
            "StructureElement(role={:?}, mathml={}, children={})",
            self.inner.role,
            py_bool(self.inner.mathml),
            self.inner.children.len()
        )
    }
}

/// Wrap `content` in a marked-content sequence with tag `tag` and MCID
/// `mcid`: `/Tag <</MCID mcid>> BDC ... EMC`.
#[pyfunction]
fn marked_content(tag: &str, mcid: i64, content: &str) -> String {
    engine::structure::marked_content(tag, mcid, content)
}

/// Wrap `content` as an artifact: `/Artifact BMC ... EMC`.
#[pyfunction]
fn artifact(content: &str) -> String {
    engine::structure::artifact(content)
}

// ---------------------------------------------------------------------------
// Navigation: destinations, links, outline, page labels
// ---------------------------------------------------------------------------

/// A destination fit: the view parameters that follow the page reference
/// in a destination array (s12.3.2, Table 149).
#[pyclass(name = "Fit", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct Fit {
    inner: engine::navigation::Fit,
}

#[pymethods]
impl Fit {
    /// `/XYZ left top zoom` — position (left, top) at the upper-left corner
    /// and magnify by `zoom`. `None` keeps the current value unchanged.
    #[staticmethod]
    #[pyo3(signature = (left = None, top = None, zoom = None))]
    fn xyz(left: Option<f64>, top: Option<f64>, zoom: Option<f64>) -> Self {
        Self {
            inner: engine::navigation::Fit::Xyz { left, top, zoom },
        }
    }

    /// `/Fit` — fit the whole page in the window.
    #[staticmethod]
    #[allow(clippy::self_named_constructors)]
    fn fit() -> Self {
        Self {
            inner: engine::navigation::Fit::Fit,
        }
    }

    /// `/FitH top` — fit the page width, top edge at `top`.
    #[staticmethod]
    #[pyo3(signature = (top = None))]
    fn fit_h(top: Option<f64>) -> Self {
        Self {
            inner: engine::navigation::Fit::FitH { top },
        }
    }

    /// `/FitV left` — fit the page height, left edge at `left`.
    #[staticmethod]
    #[pyo3(signature = (left = None))]
    fn fit_v(left: Option<f64>) -> Self {
        Self {
            inner: engine::navigation::Fit::FitV { left },
        }
    }

    /// `/FitR left bottom right top` — fit the rectangle in the window.
    #[staticmethod]
    fn fit_r(left: f64, bottom: f64, right: f64, top: f64) -> Self {
        Self {
            inner: engine::navigation::Fit::FitR {
                left,
                bottom,
                right,
                top,
            },
        }
    }

    /// `/FitB` — fit the page's bounding box in the window.
    #[staticmethod]
    fn fit_b() -> Self {
        Self {
            inner: engine::navigation::Fit::FitB,
        }
    }

    /// `/FitBH top` — fit the bounding box width, top edge at `top`.
    #[staticmethod]
    #[pyo3(signature = (top = None))]
    fn fit_bh(top: Option<f64>) -> Self {
        Self {
            inner: engine::navigation::Fit::FitBH { top },
        }
    }

    /// `/FitBV left` — fit the bounding box height, left edge at `left`.
    #[staticmethod]
    #[pyo3(signature = (left = None))]
    fn fit_bv(left: Option<f64>) -> Self {
        Self {
            inner: engine::navigation::Fit::FitBV { left },
        }
    }

    /// The fit kind: `"xyz"`, `"fit"`, `"fit_h"`, `"fit_v"`, `"fit_r"`,
    /// `"fit_b"`, `"fit_bh"` or `"fit_bv"`.
    #[getter]
    fn kind(&self) -> &'static str {
        match &self.inner {
            engine::navigation::Fit::Xyz { .. } => "xyz",
            engine::navigation::Fit::Fit => "fit",
            engine::navigation::Fit::FitH { .. } => "fit_h",
            engine::navigation::Fit::FitV { .. } => "fit_v",
            engine::navigation::Fit::FitR { .. } => "fit_r",
            engine::navigation::Fit::FitB => "fit_b",
            engine::navigation::Fit::FitBH { .. } => "fit_bh",
            engine::navigation::Fit::FitBV { .. } => "fit_bv",
        }
    }

    /// The left edge parameter, when the fit carries one.
    #[getter]
    fn left(&self) -> Option<f64> {
        match &self.inner {
            engine::navigation::Fit::Xyz { left, .. } => *left,
            engine::navigation::Fit::FitV { left } => *left,
            engine::navigation::Fit::FitR { left, .. } => Some(*left),
            engine::navigation::Fit::FitBV { left } => *left,
            _ => None,
        }
    }

    /// The top edge parameter, when the fit carries one.
    #[getter]
    fn top(&self) -> Option<f64> {
        match &self.inner {
            engine::navigation::Fit::Xyz { top, .. } => *top,
            engine::navigation::Fit::FitH { top } => *top,
            engine::navigation::Fit::FitR { top, .. } => Some(*top),
            engine::navigation::Fit::FitBH { top } => *top,
            _ => None,
        }
    }

    /// The zoom parameter (`/XYZ` only).
    #[getter]
    fn zoom(&self) -> Option<f64> {
        match &self.inner {
            engine::navigation::Fit::Xyz { zoom, .. } => *zoom,
            _ => None,
        }
    }

    /// The bottom edge parameter (`/FitR` only).
    #[getter]
    fn bottom(&self) -> Option<f64> {
        match &self.inner {
            engine::navigation::Fit::FitR { bottom, .. } => Some(*bottom),
            _ => None,
        }
    }

    /// The right edge parameter (`/FitR` only).
    #[getter]
    fn right(&self) -> Option<f64> {
        match &self.inner {
            engine::navigation::Fit::FitR { right, .. } => Some(*right),
            _ => None,
        }
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Fit>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    fn __repr__(&self) -> String {
        format!("Fit(kind='{}')", self.kind())
    }
}

/// An explicit destination (s12.3.2.2): a page plus the view fit.
#[pyclass(name = "Destination", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct Destination {
    inner: engine::navigation::Destination,
}

#[pymethods]
impl Destination {
    /// A destination on `page` (zero-based) with fit `fit` (default `/Fit`).
    #[new]
    #[pyo3(signature = (page, fit = None))]
    fn new(page: usize, fit: Option<PyRef<'_, Fit>>) -> Self {
        let fit = fit
            .map(|fit| fit.inner.clone())
            .unwrap_or(engine::navigation::Fit::Fit);
        Self {
            inner: engine::navigation::Destination::new(page, fit),
        }
    }

    /// A destination that fits the page width (`/FitH`).
    #[staticmethod]
    #[pyo3(signature = (page, top = None))]
    fn fit_h(page: usize, top: Option<f64>) -> Self {
        Self {
            inner: engine::navigation::Destination::fit_h(page, top),
        }
    }

    /// A destination that fits the page height (`/FitV`).
    #[staticmethod]
    #[pyo3(signature = (page, left = None))]
    fn fit_v(page: usize, left: Option<f64>) -> Self {
        Self {
            inner: engine::navigation::Destination::fit_v(page, left),
        }
    }

    /// A destination at position (left, top) with a zoom (`/XYZ`).
    #[staticmethod]
    #[pyo3(signature = (page, left = None, top = None, zoom = None))]
    fn xyz(page: usize, left: Option<f64>, top: Option<f64>, zoom: Option<f64>) -> Self {
        Self {
            inner: engine::navigation::Destination::xyz(page, left, top, zoom),
        }
    }

    /// The zero-based page index.
    #[getter]
    fn page(&self) -> usize {
        self.inner.page
    }

    /// The view fit.
    #[getter]
    fn fit(&self) -> Fit {
        Fit {
            inner: self.inner.fit.clone(),
        }
    }

    /// The destination array with `page_ref` as its first element.
    fn array(&self, page_ref: PyRef<'_, Value>) -> Value {
        Value::from_core(self.inner.array(page_ref.inner.clone()))
    }

    /// The destination array resolved against `document`.
    fn to_value(&self, document: PyRef<'_, Document>) -> Option<Value> {
        self.inner.to_value(document.core()).map(Value::from_core)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Destination>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    fn __repr__(&self) -> String {
        format!(
            "Destination(page={}, fit='{}')",
            self.inner.page,
            self.fit().kind()
        )
    }
}

/// What happens when a link annotation or outline item is activated.
#[pyclass(name = "LinkTarget", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct LinkTarget {
    inner: engine::navigation::LinkTarget,
}

#[pymethods]
impl LinkTarget {
    /// An explicit destination in this document.
    #[staticmethod]
    fn from_destination(destination: PyRef<'_, Destination>) -> Self {
        Self {
            inner: engine::navigation::LinkTarget::Destination(destination.inner.clone()),
        }
    }

    /// A named destination resolved through the catalog `/Names /Dests`
    /// name tree. Accepts `bytes` or `str`.
    #[staticmethod]
    fn from_named(name: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: engine::navigation::LinkTarget::NamedDestination(bytes_or_text(name, "name")?),
        })
    }

    /// A URI action.
    #[staticmethod]
    fn from_uri(uri: String) -> Self {
        Self {
            inner: engine::navigation::LinkTarget::Uri(uri),
        }
    }

    /// `"destination"`, `"named_destination"` or `"uri"`.
    #[getter]
    fn kind(&self) -> &'static str {
        match &self.inner {
            engine::navigation::LinkTarget::Destination(_) => "destination",
            engine::navigation::LinkTarget::NamedDestination(_) => "named_destination",
            engine::navigation::LinkTarget::Uri(_) => "uri",
        }
    }

    /// The explicit destination, when this is a destination target.
    #[getter]
    fn destination(&self) -> Option<Destination> {
        match &self.inner {
            engine::navigation::LinkTarget::Destination(destination) => Some(Destination {
                inner: destination.clone(),
            }),
            _ => None,
        }
    }

    /// The named destination bytes, when this is a named destination target.
    #[getter]
    fn name(&self) -> Option<Vec<u8>> {
        match &self.inner {
            engine::navigation::LinkTarget::NamedDestination(name) => Some(name.clone()),
            _ => None,
        }
    }

    /// The URI, when this is a URI target.
    #[getter]
    fn uri(&self) -> Option<String> {
        match &self.inner {
            engine::navigation::LinkTarget::Uri(uri) => Some(uri.clone()),
            _ => None,
        }
    }

    fn __repr__(&self) -> String {
        format!("LinkTarget(kind='{}')", self.kind())
    }
}

/// A link annotation (s12.5.6.5).
#[pyclass(name = "LinkAnnotation", module = "eikogram_pdf")]
#[derive(Clone)]
pub struct LinkAnnotation {
    inner: engine::navigation::LinkAnnotation,
}

#[pymethods]
impl LinkAnnotation {
    /// `rect` is `[llx lly urx ury]`; `target` is a `LinkTarget`.
    /// `highlight` is `"none"`, `"invert"`, `"outline"` or `"push"`.
    #[new]
    #[pyo3(signature = (rect, target, contents = None, border = None, highlight = None, struct_parent = None, quad_points = None))]
    fn new(
        rect: [f64; 4],
        target: PyRef<'_, LinkTarget>,
        contents: Option<String>,
        border: Option<[f64; 3]>,
        highlight: Option<String>,
        struct_parent: Option<i64>,
        quad_points: Option<Vec<f64>>,
    ) -> PyResult<Self> {
        let highlight = highlight.as_deref().map(parse_highlight).transpose()?;
        Ok(Self {
            inner: engine::navigation::LinkAnnotation {
                rect,
                target: target.inner.clone(),
                contents,
                border,
                highlight,
                struct_parent,
                quad_points,
            },
        })
    }

    /// `/Rect` — `[llx lly urx ury]` in default user space.
    #[getter]
    fn rect(&self) -> [f64; 4] {
        self.inner.rect
    }

    /// What activation does.
    #[getter]
    fn target(&self) -> LinkTarget {
        LinkTarget {
            inner: self.inner.target.clone(),
        }
    }

    /// `/Contents` — the alternative description.
    #[getter]
    fn contents(&self) -> Option<String> {
        self.inner.contents.clone()
    }

    /// `/Border` — horizontal radius, vertical radius, border width.
    #[getter]
    fn border(&self) -> Option<[f64; 3]> {
        self.inner.border
    }

    /// `/H` — the highlighting mode.
    #[getter]
    fn highlight(&self) -> Option<&'static str> {
        self.inner.highlight.map(highlight_name)
    }

    /// `/StructParent` — the annotation's structure parent key.
    #[getter]
    fn struct_parent(&self) -> Option<i64> {
        self.inner.struct_parent
    }

    /// `/QuadPoints` — 8×n numbers, one quadrilateral per four points.
    #[getter]
    fn quad_points(&self) -> Option<Vec<f64>> {
        self.inner.quad_points.clone()
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, LinkAnnotation>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    fn __repr__(&self) -> String {
        format!(
            "LinkAnnotation(rect={:?}, target='{}')",
            self.inner.rect,
            self.target().kind()
        )
    }
}

/// One outline item of the document outline tree (s12.3.3).
#[pyclass(name = "OutlineItem", module = "eikogram_pdf")]
#[derive(Clone)]
pub struct OutlineItem {
    inner: engine::navigation::OutlineItem,
}

#[pymethods]
impl OutlineItem {
    #[new]
    #[pyo3(signature = (title, target = None, children = None, open = true))]
    fn new(
        title: String,
        target: Option<PyRef<'_, LinkTarget>>,
        children: Option<Vec<PyRef<'_, OutlineItem>>>,
        open: bool,
    ) -> Self {
        Self {
            inner: engine::navigation::OutlineItem {
                title,
                target: target.map(|target| target.inner.clone()),
                children: children
                    .map(|children| children.iter().map(|child| child.inner.clone()).collect())
                    .unwrap_or_default(),
                open,
            },
        }
    }

    /// `/Title` — the text shown in the outline pane.
    #[getter]
    fn title(&self) -> String {
        self.inner.title.clone()
    }

    /// `/Dest` or `/A` — what activation does.
    #[getter]
    fn target(&self) -> Option<LinkTarget> {
        self.inner.target.clone().map(|inner| LinkTarget { inner })
    }

    /// Immediate children in display order.
    #[getter]
    fn children(&self) -> Vec<OutlineItem> {
        self.inner
            .children
            .iter()
            .cloned()
            .map(|inner| OutlineItem { inner })
            .collect()
    }

    /// Whether the item starts open (its children visible).
    #[getter]
    fn open(&self) -> bool {
        self.inner.open
    }

    fn __repr__(&self) -> String {
        format!(
            "OutlineItem(title={:?}, children={})",
            self.inner.title,
            self.inner.children.len()
        )
    }
}

/// One page-labelling range (s12.4.2).
#[pyclass(name = "PageLabelRange", module = "eikogram_pdf")]
#[derive(Clone)]
pub struct PageLabelRange {
    inner: engine::navigation::PageLabelRange,
}

#[pymethods]
impl PageLabelRange {
    /// A range starting at zero-based page `start` with numbering `style`
    /// (`"decimal"`, `"roman_upper"`, `"roman_lower"`, `"letters_upper"`,
    /// `"letters_lower"` or `"prefix_only"`).
    #[new]
    #[pyo3(signature = (start, style, prefix = None, start_number = None))]
    fn new(
        start: usize,
        style: &str,
        prefix: Option<String>,
        start_number: Option<i64>,
    ) -> PyResult<Self> {
        let style = parse_page_label_style(style)?;
        Ok(Self {
            inner: engine::navigation::PageLabelRange {
                start,
                style,
                prefix: prefix.unwrap_or_default(),
                start_number,
            },
        })
    }

    /// The zero-based index of the first page in the range.
    #[getter]
    fn start(&self) -> usize {
        self.inner.start
    }

    /// The numbering style.
    #[getter]
    fn style(&self) -> &'static str {
        page_label_style_name(self.inner.style)
    }

    /// The label prefix.
    #[getter]
    fn prefix(&self) -> String {
        self.inner.prefix.clone()
    }

    /// `/St` — the first numeric value; `None` means the default 1.
    #[getter]
    fn start_number(&self) -> Option<i64> {
        self.inner.start_number
    }

    fn __repr__(&self) -> String {
        format!(
            "PageLabelRange(start={}, style='{}', prefix={:?}, start_number={})",
            self.inner.start,
            self.style(),
            self.inner.prefix,
            py_option(&self.inner.start_number)
        )
    }
}

// ---------------------------------------------------------------------------
// Fonts
// ---------------------------------------------------------------------------

fn extract_char(value: &Bound<'_, PyAny>) -> PyResult<char> {
    if let Ok(text) = value.extract::<String>() {
        let mut chars = text.chars();
        if let (Some(character), None) = (chars.next(), chars.next()) {
            return Ok(character);
        }
        return Err(PdfError::new_err(format!(
            "expected a single character, got {text:?}"
        )));
    }
    if let Ok(code) = value.extract::<u32>() {
        return char::from_u32(code)
            .ok_or_else(|| PdfError::new_err(format!("invalid code point {code}")));
    }
    Err(PdfError::new_err(
        "expected a single character or an integer code point",
    ))
}

fn u16_set(value: &Bound<'_, PyAny>) -> PyResult<BTreeSet<u16>> {
    let mut set = BTreeSet::new();
    let iter = value
        .try_iter()
        .map_err(|_| PdfError::new_err("gids must be an iterable of integers"))?;
    for item in iter {
        set.insert(item?.extract::<u16>()?);
    }
    Ok(set)
}

/// A TrueType or OpenType (sfnt) font parsed for embedding.
#[pyclass(name = "TrueTypeFont", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct TrueTypeFont {
    inner: engine::fonts::TrueTypeFont,
}

#[pymethods]
impl TrueTypeFont {
    /// Parse an sfnt font (TrueType or OpenType). Accepts `bytes` or `str`.
    #[staticmethod]
    fn parse(data: &Bound<'_, PyAny>) -> PyResult<Self> {
        let data = bytes_or_text(data, "data")?;
        engine::fonts::TrueTypeFont::parse(&data)
            .map(|inner| Self { inner })
            .map_err(pdf_error)
    }

    /// Parse face `index` of a TrueType collection (`ttcf`), or a plain
    /// sfnt font when `index` is 0.
    #[staticmethod]
    fn parse_face(data: &Bound<'_, PyAny>, index: usize) -> PyResult<Self> {
        let data = bytes_or_text(data, "data")?;
        engine::fonts::TrueTypeFont::parse_face(&data, index)
            .map(|inner| Self { inner })
            .map_err(pdf_error)
    }

    /// Parse every face of a TrueType collection; a plain sfnt font yields
    /// its single face.
    #[staticmethod]
    fn parse_collection(data: &Bound<'_, PyAny>) -> PyResult<Vec<Self>> {
        let data = bytes_or_text(data, "data")?;
        engine::fonts::TrueTypeFont::parse_collection(&data)
            .map(|fonts| fonts.into_iter().map(|inner| Self { inner }).collect())
            .map_err(pdf_error)
    }

    /// `"true_type"` (glyf outlines) or `"cff"` (CFF in an OTTO wrapper).
    #[getter]
    fn outline(&self) -> &'static str {
        font_outline_name(self.inner.outline())
    }

    /// Whether the glyph outlines are CFF-flavoured OpenType.
    #[getter]
    fn is_cff(&self) -> bool {
        self.inner.is_cff()
    }

    /// The font's units per em (`head` table).
    #[getter]
    fn units_per_em(&self) -> u16 {
        self.inner.units_per_em()
    }

    /// The number of glyphs (`maxp` table).
    #[getter]
    fn num_glyphs(&self) -> u16 {
        self.inner.num_glyphs()
    }

    /// The PostScript name (`name` table, name id 6), when present.
    #[getter]
    fn postscript_name(&self) -> Option<String> {
        self.inner.postscript_name().map(str::to_string)
    }

    /// The glyph id for a character, given as a one-character `str` or an
    /// integer code point.
    fn glyph_id(&self, codepoint: &Bound<'_, PyAny>) -> PyResult<Option<u16>> {
        let character = extract_char(codepoint)?;
        Ok(self.inner.glyph_id(character))
    }

    /// The advance width of glyph `gid` in font units.
    fn advance_width(&self, gid: u16) -> u16 {
        self.inner.advance_width(gid)
    }

    /// The vertical advance of glyph `gid` in font units, when the font has
    /// vertical metrics.
    fn advance_height(&self, gid: u16) -> Option<u16> {
        self.inner.advance_height(gid)
    }

    /// The vertical origin of glyph `gid` in font units, when the font has
    /// vertical metrics.
    fn vertical_origin(&self, gid: u16) -> Option<i16> {
        self.inner.vertical_origin(gid)
    }

    /// The raw glyph data of glyph `gid`.
    fn glyph_data(&self, gid: u16) -> Vec<u8> {
        self.inner.glyph_data(gid).to_vec()
    }

    /// A subset containing the glyph ids `gids` (an iterable of integers).
    fn subset(&self, gids: &Bound<'_, PyAny>) -> PyResult<Vec<u8>> {
        let gids = u16_set(gids)?;
        self.inner.subset(&gids).map_err(pdf_error)
    }

    fn __repr__(&self) -> String {
        format!(
            "TrueTypeFont(outline='{}', units_per_em={}, num_glyphs={})",
            self.outline(),
            self.units_per_em(),
            self.num_glyphs()
        )
    }
}

/// A font embedded as a Type0 font with an Identity-H encoding.
#[pyclass(name = "EmbeddedFont", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct EmbeddedFont {
    inner: engine::fonts::EmbeddedFont,
}

#[pymethods]
impl EmbeddedFont {
    /// The Type0 font object number.
    #[getter]
    fn font_oid(&self) -> i64 {
        self.inner.font_oid
    }

    /// The 2-byte big-endian character codes for the embedded text.
    #[getter]
    fn encoded(&self) -> Vec<u8> {
        self.inner.encoded.clone()
    }

    /// The six-letter subset tag.
    #[getter]
    fn tag(&self) -> String {
        self.inner.tag.clone()
    }

    /// The `(character, character code)` pairs the font covers.
    #[getter]
    fn glyphs(&self) -> Vec<(String, u16)> {
        self.inner
            .glyphs
            .iter()
            .map(|(character, code)| (character.to_string(), *code))
            .collect()
    }

    /// The encoded text as a PDF hex string (`<00010002>`).
    fn hex(&self) -> String {
        self.inner.hex()
    }

    fn __repr__(&self) -> String {
        format!(
            "EmbeddedFont(font_oid={}, tag={:?}, glyphs={})",
            self.inner.font_oid,
            self.inner.tag,
            self.inner.glyphs.len()
        )
    }
}

// ---------------------------------------------------------------------------
// Conformance validation
// ---------------------------------------------------------------------------

/// One conformance diagnostic: a stable code, a severity and a message.
#[pyclass(name = "Diagnostic", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct Diagnostic {
    inner: engine::conformance::Diagnostic,
}

#[pymethods]
impl Diagnostic {
    /// The stable diagnostic code, e.g. `"PDFA4-004"`.
    #[getter]
    fn code(&self) -> &'static str {
        self.inner.code
    }

    /// `"error"` or `"warning"`.
    #[getter]
    fn severity(&self) -> &'static str {
        severity_name(self.inner.severity)
    }

    /// The human-readable message.
    #[getter]
    fn message(&self) -> String {
        self.inner.message.clone()
    }

    fn __repr__(&self) -> String {
        format!(
            "Diagnostic(code='{}', severity='{}')",
            self.inner.code,
            self.severity()
        )
    }
}

/// Validate `document` against a conformance profile (`"pdfa4"`,
/// `"pdfua2"` or `"wtpdf"`). An empty result means no diagnostics fired.
#[pyfunction]
fn validate(document: PyRef<'_, Document>, profile: &str) -> PyResult<Vec<Diagnostic>> {
    let profile = parse_profile(profile)?;
    Ok(engine::conformance::validate(document.core(), profile)
        .into_iter()
        .map(|inner| Diagnostic { inner })
        .collect())
}

/// Whether `document` has no conformance diagnostics for `profile`.
#[pyfunction]
fn conforms(document: PyRef<'_, Document>, profile: &str) -> PyResult<bool> {
    let profile = parse_profile(profile)?;
    Ok(engine::conformance::conforms(document.core(), profile))
}

// ---------------------------------------------------------------------------
// Conformance lens: diagnostics-v1 report (eikogram_pdf::conform)
// ---------------------------------------------------------------------------

/// A diagnostics-v1 conformance report: the producer, the profile checked,
/// the verdict, the severity summary and the ordered diagnostics.
///
/// `to_json()` renders the canonical diagnostics-v1 wire JSON,
/// `to_dict()` the same document as a plain Python `dict`.
#[pyclass(name = "Report", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct Report {
    inner: ::eikogram::diagnostics::Report,
}

impl Report {
    fn from_core(inner: ::eikogram::diagnostics::Report) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl Report {
    /// Whether the input conforms to the profile checked.
    #[getter]
    fn valid(&self) -> bool {
        self.inner.is_valid()
    }

    /// The tool that produced the report (`"eikogram-pdf"`).
    #[getter]
    fn producer_name(&self) -> String {
        self.inner.producer.name.clone()
    }

    /// The producer's version.
    #[getter]
    fn producer_version(&self) -> String {
        self.inner.producer.version.clone()
    }

    /// The profile id written in the report: `"structural"`, `"pdf-a-4"`,
    /// `"pdf-ua-2"` or `"wtpdf-1-0"`.
    #[getter]
    fn profile_id(&self) -> String {
        self.inner.profile.id.clone()
    }

    /// The number of error diagnostics in the summary.
    #[getter]
    fn errors(&self) -> usize {
        self.inner.summary().errors
    }

    /// The number of warning diagnostics in the summary.
    #[getter]
    fn warnings(&self) -> usize {
        self.inner.summary().warnings
    }

    /// The number of informational diagnostics in the summary.
    #[getter]
    fn infos(&self) -> usize {
        self.inner.summary().infos
    }

    /// The canonical diagnostics-v1 JSON report (two-space indent, schema
    /// member order, one trailing newline).
    fn to_json(&self) -> String {
        self.inner.to_json()
    }

    /// The report as a Python `dict`, parsed from `to_json()`.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        py.import("json")?
            .call_method1("loads", (self.inner.to_json(),))
    }

    fn __repr__(&self) -> String {
        let summary = self.inner.summary();
        format!(
            "Report(valid={}, profile_id={:?}, errors={}, warnings={}, infos={})",
            py_bool(self.inner.is_valid()),
            self.inner.profile.id,
            summary.errors,
            summary.warnings,
            summary.infos
        )
    }
}

/// Convert a conformance lens error into a `PdfError` carrying the `kind`.
fn conform_error(error: engine::conform::Error) -> PyErr {
    let message = error.to_string();
    let kind = match &error {
        engine::conform::Error::Decode(_) => "decode",
        engine::conform::Error::UnknownProfile { .. } => "unknown_profile",
    };
    let err = PdfError::new_err(message);
    Python::attach(|py| {
        let _ = err.value(py).setattr("kind", kind);
    });
    err
}

/// Validate PDF `input` — raw bytes (`bytes` or `bytearray`) or a parsed
/// `Document` — against a conformance `profile`.
///
/// `profile` is an argument name (`"pdfa4"`, `"pdfua2"`, `"wtpdf"`) or a
/// report id (`"pdf-a-4"`, `"pdf-ua-2"`, `"wtpdf-1-0"`). `None` runs the
/// default structural lens: the input must parse and no conformance
/// profile is claimed. Returns a diagnostics-v1 `Report`.
#[pyfunction]
#[pyo3(signature = (input, profile = None))]
fn conform(input: &Bound<'_, PyAny>, profile: Option<&str>) -> PyResult<Report> {
    if let Ok(document) = input.extract::<PyRef<'_, Document>>() {
        return engine::conform::validate_document(document.core(), profile)
            .map(Report::from_core)
            .map_err(conform_error);
    }
    let data = bytes_or_text(input, "input")?;
    engine::conform::validate(&data, profile)
        .map(Report::from_core)
        .map_err(conform_error)
}

// ---------------------------------------------------------------------------
// Eikogram drawing projection
// ---------------------------------------------------------------------------

/// One recorded loss of a projection: a stable code and a detail.
#[pyclass(name = "LossEntry", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct LossEntry {
    code: String,
    detail: String,
}

impl LossEntry {
    fn from_core(entry: &::eikogram::LossEntry) -> Self {
        Self {
            code: entry.code.clone(),
            detail: entry.detail.clone(),
        }
    }
}

#[pymethods]
impl LossEntry {
    /// The stable machine-readable loss code.
    #[getter]
    fn code(&self) -> String {
        self.code.clone()
    }

    /// The human-readable detail.
    #[getter]
    fn detail(&self) -> String {
        self.detail.clone()
    }

    fn __repr__(&self) -> String {
        format!("LossEntry(code={:?}, detail={:?})", self.code, self.detail)
    }
}

/// The report a projection carries: empty when faithful, one entry per
/// loss when loud. It doubles as the projection error.
#[pyclass(name = "LossReport", module = "eikogram_pdf")]
#[derive(Clone)]
pub struct LossReport {
    inner: ::eikogram::LossReport,
}

impl LossReport {
    fn from_core(inner: ::eikogram::LossReport) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl LossReport {
    /// The faithful report: nothing was lost.
    #[new]
    fn new() -> Self {
        Self {
            inner: ::eikogram::LossReport::faithful(),
        }
    }

    /// A one-entry report.
    #[staticmethod]
    fn loss(code: String, detail: String) -> Self {
        Self {
            inner: ::eikogram::LossReport::loss(code, detail),
        }
    }

    /// The recorded losses in order.
    #[getter]
    fn entries(&self) -> Vec<LossEntry> {
        self.inner
            .entries()
            .iter()
            .map(LossEntry::from_core)
            .collect()
    }

    /// Whether the projection lost nothing.
    #[getter]
    fn is_faithful(&self) -> bool {
        self.inner.is_faithful()
    }

    /// Record one loss.
    fn push(&mut self, code: String, detail: String) {
        self.inner.push(code, detail);
    }

    /// Merge another report's losses into this one.
    fn merge(&mut self, other: PyRef<'_, LossReport>) {
        self.inner.merge(other.inner.clone());
    }

    fn __len__(&self) -> usize {
        self.inner.entries().len()
    }

    fn __str__(&self) -> String {
        self.inner.to_string()
    }

    fn __repr__(&self) -> String {
        format!("LossReport(entries={})", self.inner.entries().len())
    }
}

fn item_kind(item: &::eikogram::Item) -> &'static str {
    match item {
        ::eikogram::Item::GroupOpen { .. } => "group_open",
        ::eikogram::Item::GroupClose => "group_close",
        ::eikogram::Item::StatePush => "state_push",
        ::eikogram::Item::StatePop => "state_pop",
        ::eikogram::Item::DefineClip(_) => "define_clip",
        ::eikogram::Item::DefineRasterPattern(_) => "define_raster_pattern",
        ::eikogram::Item::DefineHatchPattern(_) => "define_hatch_pattern",
        ::eikogram::Item::ClipRectangle(_) => "clip_rectangle",
        ::eikogram::Item::ClipReset => "clip_reset",
        ::eikogram::Item::ClipFromPath => "clip_from_path",
        ::eikogram::Item::Draw(_) => "draw",
    }
}

/// The format-neutral Eikogram Drawing Model drawing.
///
/// Oblong opaque handle with a readable summary; pass it back to
/// `drawing_to_document()` to lower it onto a PDF document.
#[pyclass(name = "Drawing", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct Drawing {
    inner: ::eikogram::Drawing,
}

#[pymethods]
impl Drawing {
    /// The canvas width in output units.
    #[getter]
    fn width(&self) -> f64 {
        self.inner.canvas.width
    }

    /// The canvas height in output units.
    #[getter]
    fn height(&self) -> f64 {
        self.inner.canvas.height
    }

    /// The canvas device-unit scale (1 maps coordinates directly).
    #[getter]
    fn scale(&self) -> u64 {
        self.inner.canvas.scale
    }

    /// The preamble anchor `(tx, ty)` applied to all content.
    #[getter]
    fn preamble(&self) -> (f64, f64) {
        (self.inner.canvas.preamble.tx, self.inner.canvas.preamble.ty)
    }

    /// The number of display-list items.
    #[getter]
    fn item_count(&self) -> usize {
        self.inner.items.len()
    }

    /// The display-list item kinds in order.
    #[getter]
    fn item_kinds(&self) -> Vec<&'static str> {
        self.inner.items.iter().map(item_kind).collect()
    }

    fn __len__(&self) -> usize {
        self.inner.items.len()
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Drawing>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    fn __repr__(&self) -> String {
        format!(
            "Drawing(width={:?}, height={:?}, items={})",
            self.inner.canvas.width,
            self.inner.canvas.height,
            self.inner.items.len()
        )
    }
}

/// The result of a successful page-to-drawing projection: the drawing plus
/// the loss report (empty when faithful).
#[pyclass(name = "ProjectedDrawing", module = "eikogram_pdf", frozen)]
pub struct ProjectedDrawing {
    inner: engine::ProjectedDrawing,
}

#[pymethods]
impl ProjectedDrawing {
    /// The projected drawing.
    #[getter]
    fn drawing(&self) -> Drawing {
        Drawing {
            inner: self.inner.drawing.clone(),
        }
    }

    /// The loss report (empty when faithful).
    #[getter]
    fn loss(&self) -> LossReport {
        LossReport::from_core(self.inner.loss.clone())
    }

    /// Whether the projection carried everything (an empty loss report).
    #[getter]
    fn is_faithful(&self) -> bool {
        self.inner.loss.is_faithful()
    }

    fn __repr__(&self) -> String {
        format!(
            "ProjectedDrawing(items={}, faithful={})",
            self.inner.drawing.items.len(),
            py_bool(self.inner.loss.is_faithful())
        )
    }
}

/// The result of a successful drawing-to-PDF lowering: the document plus
/// the loss report (empty when faithful).
#[pyclass(name = "LoweredDocument", module = "eikogram_pdf", frozen)]
pub struct LoweredDocument {
    inner: engine::eikogram::LoweredDocument,
}

#[pymethods]
impl LoweredDocument {
    /// The lowered one-page document.
    #[getter]
    fn document(&self) -> Document {
        Document::from_core(self.inner.document.clone())
    }

    /// The loss report (empty when faithful).
    #[getter]
    fn loss(&self) -> LossReport {
        LossReport::from_core(self.inner.loss.clone())
    }

    /// Whether the lowering carried everything (an empty loss report).
    #[getter]
    fn is_faithful(&self) -> bool {
        self.inner.loss.is_faithful()
    }

    fn __repr__(&self) -> String {
        format!(
            "LoweredDocument(objects={}, faithful={})",
            self.inner.document.objects.len(),
            py_bool(self.inner.loss.is_faithful())
        )
    }
}

/// Project one page into the Eikogram Drawing Model.
///
/// Returns the drawing with its loss report. Raises `ProjectionError` when
/// the page cannot be projected at all. When the projection was lossy but
/// produced a drawing, the returned `ProjectedDrawing.loss` lists the losses.
#[pyfunction]
fn page_to_drawing(page: PyRef<'_, Page>) -> PyResult<ProjectedDrawing> {
    let document = page.document.clone();
    let Some(inner_page) = document.page(page.index) else {
        return Err(projection_error(::eikogram::LossReport::loss(
            "no-page",
            "the page no longer exists in its document",
        )));
    };
    engine::eikogram::page_to_drawing(&inner_page)
        .map(|inner| ProjectedDrawing { inner })
        .map_err(projection_error)
}

/// Project the first page of a document into the Eikogram Drawing Model.
#[pyfunction]
fn document_to_drawing(document: PyRef<'_, Document>) -> PyResult<ProjectedDrawing> {
    engine::eikogram::document_to_drawing(document.core())
        .map(|inner| ProjectedDrawing { inner })
        .map_err(projection_error)
}

/// Lower an Eikogram drawing back into a one-page PDF document.
#[pyfunction]
fn drawing_to_document(drawing: PyRef<'_, Drawing>) -> PyResult<LoweredDocument> {
    engine::eikogram::drawing_to_document(&drawing.inner)
        .map(|inner| LoweredDocument { inner })
        .map_err(projection_error)
}

// ---------------------------------------------------------------------------
// Arlington PDF Model: definitions and typed views
// ---------------------------------------------------------------------------

/// One field row of an Arlington TSV.
#[pyclass(name = "FieldDefinition", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct FieldDefinition {
    inner: engine::arlington::FieldDefinition,
}

impl FieldDefinition {
    fn from_core(inner: &engine::arlington::FieldDefinition) -> Self {
        Self {
            inner: inner.clone(),
        }
    }
}

#[pymethods]
impl FieldDefinition {
    /// The field key.
    #[getter]
    fn key(&self) -> String {
        self.inner.key.clone()
    }

    /// The raw `Type` cell.
    #[getter]
    fn types_raw(&self) -> String {
        self.inner.types_raw.clone()
    }

    /// The raw `SinceVersion` cell.
    #[getter]
    fn since_version(&self) -> String {
        self.inner.since_version.clone()
    }

    /// The raw `DeprecatedIn` cell.
    #[getter]
    fn deprecated_in(&self) -> String {
        self.inner.deprecated_in.clone()
    }

    /// The raw `Required` cell.
    #[getter]
    fn required(&self) -> String {
        self.inner.required.clone()
    }

    /// The raw `IndirectReference` cell.
    #[getter]
    fn indirect_reference(&self) -> String {
        self.inner.indirect_reference.clone()
    }

    /// Whether the field is inheritable.
    #[getter]
    fn inheritable(&self) -> bool {
        self.inner.inheritable
    }

    /// The `DefaultValue` cell, when present.
    #[getter]
    fn default_value(&self) -> Option<String> {
        self.inner.default_value.clone()
    }

    /// The `PossibleValues` cell, when present.
    #[getter]
    fn possible_values(&self) -> Option<String> {
        self.inner.possible_values.clone()
    }

    /// The `SpecialCase` cell, when present.
    #[getter]
    fn special_case(&self) -> Option<String> {
        self.inner.special_case.clone()
    }

    /// The `Link` cell, when present.
    #[getter]
    fn link(&self) -> Option<String> {
        self.inner.link.clone()
    }

    /// The `Note` cell.
    #[getter]
    fn note(&self) -> String {
        self.inner.note.clone()
    }

    /// The bare type names the field allows (`Type` split on `;`).
    #[getter]
    fn types(&self) -> Vec<String> {
        self.inner.types().into_iter().map(str::to_string).collect()
    }

    /// `Required` is the literal `TRUE` (a `fn:` predicate is conditional).
    #[getter]
    fn always_required(&self) -> bool {
        self.inner.always_required()
    }

    /// Whether the field is a `fn:`-predicate field of any kind.
    #[getter]
    fn is_predicated(&self) -> bool {
        self.inner.is_predicated()
    }

    fn __repr__(&self) -> String {
        format!("FieldDefinition(key={:?})", self.inner.key)
    }
}

/// One Arlington object type definition (one TSV file).
#[pyclass(name = "ObjectDefinition", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct ObjectDefinition {
    inner: engine::arlington::ObjectDefinition,
}

impl ObjectDefinition {
    fn from_core(inner: engine::arlington::ObjectDefinition) -> Self {
        Self { inner }
    }

    fn from_core_ref(inner: &engine::arlington::ObjectDefinition) -> Self {
        Self {
            inner: inner.clone(),
        }
    }
}

#[pymethods]
impl ObjectDefinition {
    /// The definition name (its TSV name, e.g. `"PageObject"`).
    #[getter]
    fn name(&self) -> String {
        self.inner.name.clone()
    }

    /// The field definitions in TSV order.
    #[getter]
    fn fields(&self) -> Vec<FieldDefinition> {
        self.inner
            .fields
            .iter()
            .map(FieldDefinition::from_core)
            .collect()
    }

    /// The declared field names in TSV order.
    #[getter]
    fn keys(&self) -> Vec<String> {
        self.inner.keys().map(str::to_string).collect()
    }

    /// Whether this is a map-style definition (wildcard `*` first).
    #[getter]
    fn is_map(&self) -> bool {
        self.inner.is_map()
    }

    /// Whether any field is the wildcard `*`.
    #[getter]
    fn has_wildcard(&self) -> bool {
        self.inner.has_wildcard()
    }

    /// The field definition for `key`, when the type declares one.
    fn field(&self, key: &str) -> Option<FieldDefinition> {
        self.inner.field(key).map(FieldDefinition::from_core)
    }

    fn __repr__(&self) -> String {
        format!(
            "ObjectDefinition(name={:?}, fields={})",
            self.inner.name,
            self.inner.fields.len()
        )
    }
}

/// The vendored Arlington object definitions (613 TSV types).
#[pyclass(name = "Definitions", module = "eikogram_pdf", frozen)]
pub struct Definitions;

#[pymethods]
impl Definitions {
    /// The definition for `name`, when present.
    fn get(&self, name: &str) -> Option<ObjectDefinition> {
        engine::arlington::definitions()
            .get(name)
            .map(ObjectDefinition::from_core_ref)
    }

    /// Whether a definition for `name` exists.
    fn contains(&self, name: &str) -> bool {
        engine::arlington::definitions().contains(name)
    }

    /// All definition names.
    #[getter]
    fn names(&self) -> Vec<String> {
        engine::arlington::definitions()
            .names()
            .map(str::to_string)
            .collect()
    }

    fn __len__(&self) -> usize {
        engine::arlington::definitions().len()
    }

    fn __contains__(&self, name: &str) -> bool {
        engine::arlington::definitions().contains(name)
    }

    fn __repr__(&self) -> String {
        format!(
            "Definitions(len={})",
            engine::arlington::definitions().len()
        )
    }
}

/// The vendored Arlington model definitions.
#[pyfunction]
fn arlington_definitions() -> Definitions {
    Definitions
}

/// The Arlington object definition for `name`, when present.
#[pyfunction]
fn arlington_object_definition(name: &str) -> Option<ObjectDefinition> {
    engine::arlington::object_definition(name).map(ObjectDefinition::from_core_ref)
}

/// Parse one Arlington TSV text into an object definition.
#[pyfunction]
fn arlington_parse_object_definition(name: &str, text: &str) -> ObjectDefinition {
    ObjectDefinition::from_core(engine::arlington::parse_object_definition(name, text))
}

/// A PDF version number, ordered by `(major, minor)`.
#[pyclass(name = "PdfVersion", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct PdfVersion {
    inner: engine::arlington::predicate::PdfVersion,
}

#[pymethods]
impl PdfVersion {
    #[new]
    fn new(major: u32, minor: u32) -> Self {
        Self {
            inner: engine::arlington::predicate::PdfVersion::new(major, minor),
        }
    }

    /// The latest version (2.0).
    #[staticmethod]
    fn latest() -> Self {
        Self {
            inner: engine::arlington::predicate::PdfVersion::LATEST,
        }
    }

    /// Parse a bare version `"1.7"`.
    #[staticmethod]
    fn parse(text: &str) -> Option<Self> {
        engine::arlington::predicate::PdfVersion::parse(text).map(|inner| Self { inner })
    }

    /// Parse an Arlington TSV version cell.
    #[staticmethod]
    fn from_tsv_cell(cell: &str) -> Option<Self> {
        engine::arlington::predicate::PdfVersion::from_tsv_cell(cell).map(|inner| Self { inner })
    }

    /// The major version.
    #[getter]
    fn major(&self) -> u32 {
        self.inner.major
    }

    /// The minor version.
    #[getter]
    fn minor(&self) -> u32 {
        self.inner.minor
    }

    fn __str__(&self) -> String {
        self.inner.to_string()
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, PdfVersion>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    fn __repr__(&self) -> String {
        format!("PdfVersion({}.{})", self.inner.major, self.inner.minor)
    }
}

/// A COS value decoded by the Arlington type of its field.
#[pyclass(name = "TypedValue", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct TypedValue {
    inner: engine::arlington::typed::TypedValue,
}

impl TypedValue {
    fn from_core(inner: engine::arlington::typed::TypedValue) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl TypedValue {
    /// The value kind: `"null"`, `"boolean"`, `"integer"`, `"number"`,
    /// `"bitmask"`, `"name"`, `"text"`, `"ascii"`, `"bytes"`, `"date"`,
    /// `"rectangle"`, `"matrix"`, `"array"`, `"dictionary"`, `"stream"` or
    /// `"other"`.
    #[getter]
    fn kind(&self) -> &'static str {
        use engine::arlington::typed::TypedValue as Core;
        match &self.inner {
            Core::Null => "null",
            Core::Boolean(_) => "boolean",
            Core::Integer(_) => "integer",
            Core::Number(_) => "number",
            Core::Bitmask(_) => "bitmask",
            Core::Name(_) => "name",
            Core::Text(_) => "text",
            Core::Ascii(_) => "ascii",
            Core::Bytes(_) => "bytes",
            Core::Date(_) => "date",
            Core::Rectangle(_) => "rectangle",
            Core::Matrix(_) => "matrix",
            Core::Array(_) => "array",
            Core::Dictionary(_) => "dictionary",
            Core::Stream(_) => "stream",
            Core::Other(_) => "other",
        }
    }

    /// The decoded Python value: `None`, `bool`, `int`, `float`, `str`,
    /// `bytes`, a list of floats (rectangle/matrix), a list of `Value`
    /// (array) or a `Value` (dictionary/stream/other).
    #[getter]
    fn value<'py>(&self, py: Python<'py>) -> PyResult<Py<PyAny>> {
        use engine::arlington::typed::TypedValue as Core;
        match &self.inner {
            Core::Null => Ok(py.None()),
            Core::Boolean(value) => (*value).into_py_any(py),
            Core::Integer(value) | Core::Bitmask(value) => (*value).into_py_any(py),
            Core::Number(value) => (*value).into_py_any(py),
            Core::Name(text) | Core::Text(text) | Core::Ascii(text) | Core::Date(text) => {
                text.clone().into_py_any(py)
            }
            Core::Bytes(bytes) => bytes.clone().into_py_any(py),
            Core::Rectangle(values) => (*values).into_py_any(py),
            Core::Matrix(values) => (*values).into_py_any(py),
            Core::Array(items) => items
                .iter()
                .cloned()
                .map(Value::from_core)
                .collect::<Vec<Value>>()
                .into_py_any(py),
            Core::Dictionary(value) | Core::Stream(value) | Core::Other(value) => {
                Value::from_core(value.clone()).into_py_any(py)
            }
        }
    }

    fn __repr__(&self) -> String {
        format!("TypedValue(kind='{}')", self.kind())
    }
}

/// One field-validation finding.
#[pyclass(name = "Finding", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct Finding {
    inner: engine::arlington::typed::Finding,
}

#[pymethods]
impl Finding {
    /// The field key the finding is about.
    #[getter]
    fn key(&self) -> String {
        self.inner.key.clone()
    }

    /// The human-readable message.
    #[getter]
    fn message(&self) -> String {
        self.inner.message.clone()
    }

    fn __repr__(&self) -> String {
        format!(
            "Finding(key={:?}, message={:?})",
            self.inner.key, self.inner.message
        )
    }
}

/// A COS dictionary or stream with its Arlington object definition.
#[pyclass(name = "TypedObject", module = "eikogram_pdf", frozen)]
pub struct TypedObject {
    document: engine::Document,
    value: engine::Value,
}

impl TypedObject {
    fn view(&self) -> Option<engine::arlington::typed::TypedObject<'_>> {
        engine::arlington::typed::typed(&self.document, &self.value)
    }
}

#[pymethods]
impl TypedObject {
    /// The Arlington object definition this object was classified under.
    #[getter]
    fn definition(&self) -> Option<ObjectDefinition> {
        self.view()
            .map(|view| ObjectDefinition::from_core_ref(view.definition()))
    }

    /// The definition's name (its TSV name, e.g. `"PageObject"`).
    #[getter]
    fn type_name(&self) -> Option<String> {
        self.view().map(|view| view.type_name().to_string())
    }

    /// The typed dictionary or stream.
    #[getter]
    fn value(&self) -> Value {
        Value::from_core(self.value.clone())
    }

    /// The document's PDF version, as the validators see it.
    #[getter]
    fn version(&self) -> Option<PdfVersion> {
        self.view().map(|view| PdfVersion {
            inner: view.version(),
        })
    }

    /// The Arlington field definition for `key`.
    fn field_definition(&self, key: &str) -> Option<FieldDefinition> {
        self.view()
            .and_then(|view| view.field_definition(key).map(FieldDefinition::from_core))
    }

    /// The dereferenced raw COS value of `key`, when present.
    fn raw(&self, key: &str) -> Option<Value> {
        self.view()
            .and_then(|view| view.raw(key).cloned().map(Value::from_core))
    }

    /// The value of `key`, decoded by its Arlington field type.
    fn get(&self, key: &str) -> Option<TypedValue> {
        self.view()
            .and_then(|view| view.get(key))
            .map(TypedValue::from_core)
    }

    /// The field's identifier-values list (`PossibleValues`), when it is a
    /// plain enumeration.
    fn allowed_values(&self, key: &str) -> Vec<String> {
        self.view()
            .map(|view| view.allowed_values(key))
            .unwrap_or_default()
    }

    /// Validate the object's fields against its Arlington definition.
    fn validate(&self) -> Vec<Finding> {
        self.view()
            .map(|view| {
                view.validate()
                    .into_iter()
                    .map(|inner| Finding { inner })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn __repr__(&self) -> String {
        format!("TypedObject(type_name={})", py_option(&self.type_name()))
    }
}

/// The coverage of the Arlington definitions by the typed layer.
#[pyclass(name = "Coverage", module = "eikogram_pdf", frozen)]
pub struct Coverage {
    inner: engine::arlington::typed::Coverage,
}

#[pymethods]
impl Coverage {
    /// Definitions reachable by `/Type` (+ `/Subtype`) classification.
    #[getter]
    fn covered(&self) -> Vec<String> {
        self.inner
            .covered
            .iter()
            .map(|name| name.to_string())
            .collect()
    }

    /// Definitions without a `/Type` identity.
    #[getter]
    fn not_applicable(&self) -> Vec<String> {
        self.inner
            .not_applicable
            .iter()
            .map(|name| name.to_string())
            .collect()
    }

    /// Definitions with a `/Type` identity that `classify` cannot select.
    #[getter]
    fn gap(&self) -> Vec<String> {
        self.inner.gap.iter().map(|name| name.to_string()).collect()
    }

    /// The total number of definitions covered by the report.
    #[getter]
    fn total(&self) -> usize {
        self.inner.total()
    }

    fn __repr__(&self) -> String {
        format!(
            "Coverage(covered={}, not_applicable={}, gap={})",
            self.inner.covered.len(),
            self.inner.not_applicable.len(),
            self.inner.gap.len()
        )
    }
}

/// Classify a COS value by its `/Type` (+ `/Subtype`) Arlington definition.
#[pyfunction]
fn arlington_classify(value: PyRef<'_, Value>) -> Option<ObjectDefinition> {
    engine::arlington::typed::classify(&value.inner).map(ObjectDefinition::from_core_ref)
}

/// The Arlington-typed view of `value` against `document`.
#[pyfunction]
fn arlington_typed(document: PyRef<'_, Document>, value: PyRef<'_, Value>) -> Option<TypedObject> {
    engine::arlington::typed::typed(document.core(), &value.inner).map(|_| TypedObject {
        document: document.core().clone(),
        value: value.inner.clone(),
    })
}

/// Compute the coverage of the Arlington definitions by the typed layer.
#[pyfunction]
fn arlington_coverage() -> Coverage {
    Coverage {
        inner: engine::arlington::typed::coverage(),
    }
}

// ---------------------------------------------------------------------------
// Tokenizer, Parser, Source
// ---------------------------------------------------------------------------

fn token_kind_name(kind: &engine::source::TokenKind) -> &'static str {
    use engine::source::TokenKind;
    match kind {
        TokenKind::True => "true",
        TokenKind::False => "false",
        TokenKind::Null => "null",
        TokenKind::Integer(_) => "integer",
        TokenKind::Real(_) => "real",
        TokenKind::Name(_) => "name",
        TokenKind::String(_) => "string",
        TokenKind::HexString(_) => "hex_string",
        TokenKind::ArrayOpen => "array_open",
        TokenKind::ArrayClose => "array_close",
        TokenKind::DictOpen => "dict_open",
        TokenKind::DictClose => "dict_close",
        TokenKind::Keyword(_) => "keyword",
    }
}

/// One token with the byte position it started at.
#[pyclass(name = "Token", module = "eikogram_pdf", frozen)]
#[derive(Clone)]
pub struct Token {
    inner: engine::source::Token,
}

impl Token {
    fn from_core(inner: engine::source::Token) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl Token {
    /// The token kind: `"true"`, `"false"`, `"null"`, `"integer"`, `"real"`,
    /// `"name"`, `"string"`, `"hex_string"`, `"array_open"`,
    /// `"array_close"`, `"dict_open"`, `"dict_close"` or `"keyword"`.
    #[getter]
    fn kind(&self) -> &'static str {
        token_kind_name(&self.inner.kind)
    }

    /// The byte position the token started at.
    #[getter]
    fn position(&self) -> usize {
        self.inner.position
    }

    /// The token payload: an `int` for integers, a `float` for reals,
    /// `bytes` for names, strings, hex strings and keywords; `None`
    /// otherwise.
    #[getter]
    fn value<'py>(&self, py: Python<'py>) -> PyResult<Py<PyAny>> {
        use engine::source::TokenKind;
        match &self.inner.kind {
            TokenKind::Integer(value) => (*value).into_py_any(py),
            TokenKind::Real(value) => (*value).into_py_any(py),
            TokenKind::Name(bytes)
            | TokenKind::String(bytes)
            | TokenKind::HexString(bytes)
            | TokenKind::Keyword(bytes) => bytes.clone().into_py_any(py),
            _ => Ok(py.None()),
        }
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Token>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    fn __repr__(&self) -> String {
        format!(
            "Token(kind='{}', position={})",
            self.kind(),
            self.inner.position
        )
    }
}

/// A pull-based tokenizer over PDF bytes.
#[pyclass(name = "Tokenizer", module = "eikogram_pdf")]
#[derive(Clone)]
pub struct Tokenizer {
    data: Vec<u8>,
    pos: usize,
}

#[pymethods]
impl Tokenizer {
    /// A tokenizer positioned at byte 0. Accepts `bytes` or `str`.
    #[new]
    fn new(input: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            data: bytes_or_text(input, "input")?,
            pos: 0,
        })
    }

    /// A tokenizer positioned at byte offset `pos`.
    #[staticmethod]
    fn at(input: &Bound<'_, PyAny>, pos: usize) -> PyResult<Self> {
        Ok(Self {
            data: bytes_or_text(input, "input")?,
            pos,
        })
    }

    /// The current byte position.
    #[getter]
    fn pos(&self) -> usize {
        self.pos
    }

    /// The whole input.
    #[getter]
    fn input(&self) -> Vec<u8> {
        self.data.clone()
    }

    /// The next token without consuming it.
    fn peek(&mut self) -> PyResult<Option<Token>> {
        let mut tokenizer = engine::source::Tokenizer::at(&self.data, self.pos);
        let token = tokenizer.peek().map_err(pdf_error)?;
        Ok(token.map(Token::from_core))
    }

    /// Read one token, or `None` at end of input.
    fn next_token(&mut self) -> PyResult<Option<Token>> {
        let mut tokenizer = engine::source::Tokenizer::at(&self.data, self.pos);
        let token = tokenizer.next_token().map_err(pdf_error)?;
        self.pos = tokenizer.pos();
        Ok(token.map(Token::from_core))
    }

    fn __repr__(&self) -> String {
        format!("Tokenizer(pos={}, len={})", self.pos, self.data.len())
    }
}

/// A recursive-descent COS parser over PDF bytes.
#[pyclass(name = "Parser", module = "eikogram_pdf")]
#[derive(Clone)]
pub struct Parser {
    data: Vec<u8>,
    pos: usize,
}

#[pymethods]
impl Parser {
    /// A parser over `input` (`bytes` or `str`), positioned at byte 0.
    #[new]
    fn new(input: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            data: bytes_or_text(input, "input")?,
            pos: 0,
        })
    }

    /// The byte position the tokenizer sits at — the end of the last
    /// parsed construct.
    fn tokenizer_position(&self) -> usize {
        self.pos
    }

    /// Parse one value, or `None` at end of input.
    fn parse_value(&mut self) -> PyResult<Option<Value>> {
        let mut parser =
            engine::source::Parser::new(engine::source::Tokenizer::at(&self.data, self.pos));
        let value = parser.parse_value().map_err(pdf_error)?;
        self.pos = parser.tokenizer_position();
        Ok(value.map(Value::from_core))
    }

    /// Parse `<N> <G> obj <body> endobj` with an optional stream; returns
    /// `(oid, gen, value)` or `None` at end of input.
    fn parse_indirect_object(&mut self) -> PyResult<Option<(i64, i64, Value)>> {
        let mut parser =
            engine::source::Parser::new(engine::source::Tokenizer::at(&self.data, self.pos));
        let parsed = parser.parse_indirect_object().map_err(pdf_error)?;
        self.pos = parser.tokenizer_position();
        Ok(parsed.map(|(oid, gen, value)| (oid, gen, Value::from_core(value))))
    }

    fn __repr__(&self) -> String {
        format!("Parser(pos={}, len={})", self.pos, self.data.len())
    }
}

/// The raw reading layer: bytes to a `Document`.
#[pyclass(name = "Source", module = "eikogram_pdf", frozen)]
pub struct Source;

#[pymethods]
impl Source {
    /// Parse a complete PDF byte structure.
    #[staticmethod]
    fn parse(input: &Bound<'_, PyAny>) -> PyResult<Document> {
        parse(input)
    }

    /// Parse a PDF, supplying a password for encrypted documents.
    #[staticmethod]
    fn parse_with_password(
        input: &Bound<'_, PyAny>,
        password: &Bound<'_, PyAny>,
    ) -> PyResult<Document> {
        parse_with_password(input, password)
    }

    /// Parse a PDF with the scan-based cross-reference rebuild fallback.
    #[staticmethod]
    fn parse_recovering(input: &Bound<'_, PyAny>) -> PyResult<Document> {
        parse_recovering(input)
    }

    /// Assemble file bytes back from a parsed document.
    #[staticmethod]
    fn to_bytes(document: PyRef<'_, Document>) -> Vec<u8> {
        to_bytes(document)
    }
}

// ---------------------------------------------------------------------------
// Module registration
// ---------------------------------------------------------------------------

/// Python bindings for the eikogram-pdf PDF document model (COS objects,
/// pages, content streams), the deterministic writer and the Eikogram
/// drawing projection.
#[pymodule]
fn eikogram_pdf(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("__version__", env!("CARGO_PKG_VERSION"))?;
    module.add("PdfError", module.py().get_type::<PdfError>())?;
    module.add("ProjectionError", module.py().get_type::<ProjectionError>())?;
    module.add("PDF2_NAMESPACE", engine::structure::PDF2_NAMESPACE)?;
    module.add("MATHML_NAMESPACE", engine::structure::MATHML_NAMESPACE)?;
    module.add("ARLINGTON_MODEL_VERSION", engine::arlington::MODEL_VERSION)?;

    module.add_class::<Value>()?;
    module.add_class::<Object>()?;
    module.add_class::<XrefEntry>()?;
    module.add_class::<XrefSection>()?;
    module.add_class::<Linearization>()?;
    module.add_class::<Document>()?;
    module.add_class::<Page>()?;
    module.add_class::<Operation>()?;
    module.add_class::<InlineImage>()?;
    module.add_class::<Conformance>()?;
    module.add_class::<EncryptionOptions>()?;
    module.add_class::<DocumentInfo>()?;
    module.add_class::<ViewerPreferences>()?;
    module.add_class::<StructureChild>()?;
    module.add_class::<StructureElement>()?;
    module.add_class::<Fit>()?;
    module.add_class::<Destination>()?;
    module.add_class::<LinkTarget>()?;
    module.add_class::<LinkAnnotation>()?;
    module.add_class::<OutlineItem>()?;
    module.add_class::<PageLabelRange>()?;
    module.add_class::<TrueTypeFont>()?;
    module.add_class::<EmbeddedFont>()?;
    module.add_class::<Diagnostic>()?;
    module.add_class::<Report>()?;
    module.add_class::<LossEntry>()?;
    module.add_class::<LossReport>()?;
    module.add_class::<Drawing>()?;
    module.add_class::<ProjectedDrawing>()?;
    module.add_class::<LoweredDocument>()?;
    module.add_class::<FieldDefinition>()?;
    module.add_class::<ObjectDefinition>()?;
    module.add_class::<Definitions>()?;
    module.add_class::<PdfVersion>()?;
    module.add_class::<TypedValue>()?;
    module.add_class::<Finding>()?;
    module.add_class::<TypedObject>()?;
    module.add_class::<Coverage>()?;
    module.add_class::<Token>()?;
    module.add_class::<Tokenizer>()?;
    module.add_class::<Parser>()?;
    module.add_class::<Source>()?;

    module.add_function(wrap_pyfunction!(parse, module)?)?;
    module.add_function(wrap_pyfunction!(parse_with_password, module)?)?;
    module.add_function(wrap_pyfunction!(parse_recovering, module)?)?;
    module.add_function(wrap_pyfunction!(to_bytes, module)?)?;
    module.add_function(wrap_pyfunction!(serialize, module)?)?;
    module.add_function(wrap_pyfunction!(serialize_indirect, module)?)?;
    module.add_function(wrap_pyfunction!(parse_content, module)?)?;
    module.add_function(wrap_pyfunction!(encode_name, module)?)?;
    module.add_function(wrap_pyfunction!(decode_name, module)?)?;
    module.add_function(wrap_pyfunction!(text_string, module)?)?;
    module.add_function(wrap_pyfunction!(decode_stream, module)?)?;
    module.add_function(wrap_pyfunction!(write, module)?)?;
    module.add_function(wrap_pyfunction!(write_encrypted, module)?)?;
    module.add_function(wrap_pyfunction!(write_conforming, module)?)?;
    module.add_function(wrap_pyfunction!(write_pdfa4, module)?)?;
    module.add_function(wrap_pyfunction!(write_pdfua2, module)?)?;
    module.add_function(wrap_pyfunction!(write_wtpdf, module)?)?;
    module.add_function(wrap_pyfunction!(write_incremental, module)?)?;
    module.add_function(wrap_pyfunction!(write_linearized, module)?)?;
    module.add_function(wrap_pyfunction!(marked_content, module)?)?;
    module.add_function(wrap_pyfunction!(artifact, module)?)?;
    module.add_function(wrap_pyfunction!(validate, module)?)?;
    module.add_function(wrap_pyfunction!(conforms, module)?)?;
    module.add_function(wrap_pyfunction!(conform, module)?)?;
    module.add_function(wrap_pyfunction!(page_to_drawing, module)?)?;
    module.add_function(wrap_pyfunction!(document_to_drawing, module)?)?;
    module.add_function(wrap_pyfunction!(drawing_to_document, module)?)?;
    module.add_function(wrap_pyfunction!(arlington_definitions, module)?)?;
    module.add_function(wrap_pyfunction!(arlington_object_definition, module)?)?;
    module.add_function(wrap_pyfunction!(arlington_parse_object_definition, module)?)?;
    module.add_function(wrap_pyfunction!(arlington_classify, module)?)?;
    module.add_function(wrap_pyfunction!(arlington_typed, module)?)?;
    module.add_function(wrap_pyfunction!(arlington_coverage, module)?)?;

    // maturin's generated package wrapper re-exports through `import *`,
    // which follows `__all__` — keep `__version__` in it so
    // `eikogram_pdf.__version__` is visible. Set it last: PyO3 appends every
    // name added through `PyModule::add` to an existing list-valued `__all__`.
    module.add(
        "__all__",
        vec![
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
        ],
    )?;
    Ok(())
}
