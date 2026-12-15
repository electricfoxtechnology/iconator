#!/usr/bin/env bash
# Seed a handful of SVGs into the *local* wrangler R2 simulator for wrangler dev.
# Does not touch remote buckets. Requires wrangler.jsonc in the repo root.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

BUCKET="iconator-icons"
IDS=(525 381 862 1054)

if [[ -x "$ROOT/node_modules/.bin/wrangler" ]]; then
  WRANGLER=("$ROOT/node_modules/.bin/wrangler")
elif command -v wrangler >/dev/null 2>&1; then
  WRANGLER=(wrangler)
elif command -v npx >/dev/null 2>&1; then
  WRANGLER=(npx wrangler)
else
  echo "wrangler/npx is not on PATH." >&2
  exit 1
fi

for id in "${IDS[@]}"; do
  svg="$ROOT/icons/${id}.svg"
  if [[ ! -f "$svg" ]]; then
    echo "missing $svg" >&2
    exit 1
  fi
  "${WRANGLER[@]}" r2 object put "${BUCKET}/${id}.svg" \
    --file "$svg" \
    --content-type "image/svg+xml" \
    --local
done

echo "Seeded ${#IDS[@]} SVGs into local r2://${BUCKET}/"
