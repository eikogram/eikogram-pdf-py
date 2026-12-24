"""PEP 561 type information: the stub and py.typed marker ship with the package."""

from __future__ import annotations

import importlib.resources
import re

import eikogram_pdf

CONSTANTS = {
    "__version__",
    "ARLINGTON_MODEL_VERSION",
    "PDF2_NAMESPACE",
    "MATHML_NAMESPACE",
}


def test_package_ships_pep561_type_information():
    package = importlib.resources.files("eikogram_pdf")
    assert (package / "py.typed").is_file()
    stub = (package / "__init__.pyi").read_text(encoding="utf-8")
    assert "__version__: str" in stub
    for name in eikogram_pdf.__all__:
        if name in CONSTANTS:
            assert re.search(rf"^{name}\b[^=]*:", stub, re.M), f"{name} missing from the stub"
            continue
        if name[0].isupper():
            assert re.search(rf"^class {name}\b", stub, re.M), f"{name} missing from the stub"
        else:
            assert re.search(rf"^def {name}\b", stub, re.M), f"{name} missing from the stub"
