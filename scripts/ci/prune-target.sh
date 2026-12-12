#!/usr/bin/env bash
# Removes the workspace's own build artefacts from target/, leaving the dependencies' artefacts,
# so a saved cache does not change with every commit. The own artefacts are the three libraries,
# the example program (`geppui-consumer`) and the layout engine's integration tests (`area`,
# `invariants`).
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
[ -d "$root/target" ] || exit 0
find "$root/target" -type d -name incremental -prune -exec rm -rf {} +
for profile in "$root"/target/*/; do
  for kind in deps .fingerprint build; do
    [ -d "$profile$kind" ] || continue
    find "$profile$kind" -maxdepth 1 \( -name 'geppui*' -o -name 'libgeppui*' \
      -o -name 'area-*' -o -name 'invariants-*' \) -exec rm -rf {} +
  done
  find "$profile" -maxdepth 1 -type f -name 'geppui*' -delete
done
