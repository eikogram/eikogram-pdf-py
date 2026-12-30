"""eikogram_pdf — Python bindings for the eikogram-pdf PDF document model.

The compiled extension module lives in ``eikogram_pdf.eikogram_pdf``; this
package re-exports its public API (the reader, COS value model, page and
content-stream model, deterministic writer, metadata/structure/navigation
builders, font embedding, conformance validation and the diagnostics-v1
report lens, the Eikogram drawing projection and the Arlington object
model).
"""

from .eikogram_pdf import *  # noqa: F403
from . import eikogram_pdf

__doc__ = eikogram_pdf.__doc__
if hasattr(eikogram_pdf, "__all__"):
    __all__ = eikogram_pdf.__all__
