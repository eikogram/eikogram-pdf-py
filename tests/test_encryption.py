"""AES-256 encryption writer and password-based reading."""

from __future__ import annotations

import pytest

from _support import V, minimal_document

import eikogram_pdf


def test_encryption_options_defaults_and_accessors():
    options = eikogram_pdf.EncryptionOptions()
    assert options.user_password == b""
    assert options.owner_password == b""
    assert options.permissions == -4
    assert options.encrypt_metadata is True

    options.user_password = "secret"
    assert options.user_password == b"secret"
    options.owner_password = b"owner"
    assert options.owner_password == b"owner"
    options.permissions = -3904
    assert options.permissions == -3904
    options.encrypt_metadata = False
    assert options.encrypt_metadata is False
    assert repr(options) == "EncryptionOptions(permissions=-3904, encrypt_metadata=False)"

    str_options = eikogram_pdf.EncryptionOptions(
        user_password="user", owner_password="owner", permissions=-4
    )
    assert str_options.user_password == b"user"


def test_write_encrypted_round_trip():
    document = minimal_document(content=b"1 0 0 1 0 0 cm")
    options = eikogram_pdf.EncryptionOptions(user_password="secret", owner_password="owner")
    data = eikogram_pdf.write_encrypted(document, options)
    assert data.startswith(b"%PDF-2.0\n")

    for password in ("secret", "owner"):
        reparsed = eikogram_pdf.parse_with_password(data, password)
        assert len(reparsed.pages()) == 1
        assert reparsed.pages()[0].content_bytes() == b"1 0 0 1 0 0 cm"

    with pytest.raises(eikogram_pdf.PdfError) as excinfo:
        eikogram_pdf.parse(data)
    assert excinfo.value.kind == "encryption"

    with pytest.raises(eikogram_pdf.PdfError) as excinfo:
        eikogram_pdf.parse_with_password(data, "wrong")
    assert excinfo.value.kind == "encryption"


def test_encrypt_dictionary_is_v5_r6_aesv3():
    document = minimal_document()
    options = eikogram_pdf.EncryptionOptions(user_password="secret", owner_password="owner")
    data = eikogram_pdf.write_encrypted(document, options)
    reparsed = eikogram_pdf.parse_with_password(data, "secret")

    encrypt_reference = reparsed.trailer.get("Encrypt")
    assert encrypt_reference.kind == "reference"
    encrypt = reparsed.object(encrypt_reference.oid).value
    assert encrypt.get("Filter").name == b"Standard"
    assert encrypt.get("V").integer == 5
    assert encrypt.get("R").integer == 6
    assert encrypt.get("Length").integer == 256
    assert encrypt.get("P").integer == -4
    assert encrypt.get("StmF").name == b"StdCF"
    assert encrypt.get("StrF").name == b"StdCF"
    filter_dict = encrypt.get("CF").get("StdCF")
    assert filter_dict.get("CFM").name == b"AESV3"
    assert filter_dict.get("Length").integer == 32
    assert encrypt.get("O").bytes != b""
    assert encrypt.get("U").bytes != b""
