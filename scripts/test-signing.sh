#!/usr/bin/env bash
# Check the distribution image and the actual application inside it.
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/developer-id.sh"

image="${1:?Provide the notarized disk image path}"
verify_developer_id "$image"
xcrun stapler validate "$image"
spctl --assess --type open --context context:primary-signature --verbose=2 "$image"

mount_dir="$(mktemp -d -t tunnelwing-verify)"
trap 'rmdir "$mount_dir"' EXIT
hdiutil attach "$image" -readonly -nobrowse -mountpoint "$mount_dir" -quiet
trap 'hdiutil detach "$mount_dir" -quiet && rmdir "$mount_dir"' EXIT
verify_developer_id "$mount_dir/TunnelWing.app"
spctl --assess --type execute --verbose=2 "$mount_dir/TunnelWing.app"
