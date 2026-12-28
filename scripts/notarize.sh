#!/usr/bin/env bash
# Submit the signed disk image. Pass the ID of a previous submission to resume
# without rebuilding or uploading the same image again.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
source scripts/developer-id.sh

profile="${NOTARY_PROFILE:-TunnelWing}"
submission="${2:-}"
name="${1##*/}"
mkdir -p dist/notarized
stage="$(mktemp -d dist/notarized/.notarize-XXXXXXXX)"
trap 'rm -rf "$stage"' EXIT
image="$stage/$name"
cp "$1" "$image"
verify_developer_id "$image"

if [[ -z "$submission" ]]; then
  echo "Submitting $name to Apple using keychain profile $profile."
  xcrun notarytool submit "$image" --keychain-profile "$profile" --no-wait \
    --output-format json > "$stage/submission.json"
  submission="$(plutil -extract id raw -expect string "$stage/submission.json")"
fi
echo "Notarization submission: $submission"
xcrun notarytool wait "$submission" --keychain-profile "$profile" \
  --output-format json > "$stage/result.json"
status="$(plutil -extract status raw -expect string "$stage/result.json")"
echo "Notarization status: $status"
if [[ "$status" != Accepted ]]; then
  xcrun notarytool log "$submission" --keychain-profile "$profile" >&2
  exit 1
fi

xcrun stapler staple "$image"
./scripts/test-signing.sh "$image"
mv "$image" "dist/notarized/$name"
echo "Notarized and verified dist/notarized/$name"
