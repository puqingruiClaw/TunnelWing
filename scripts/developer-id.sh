#!/usr/bin/env bash
# codesign resolves a unique name in the keychain or accepts a full fingerprint.
CODESIGN_ID="${CODESIGN_ID:-Developer ID Application:}"

verify_developer_id() {
  # This extension identifies an Apple-issued Developer ID Application certificate.
  codesign --verify --deep --strict --verbose=1 \
    -R '=anchor apple generic and certificate leaf[field.1.2.840.113635.100.6.1.13] exists' "$1" || return 1
  codesign --display --verbose=4 "$1" 2>&1 | grep '^Timestamp='
}
