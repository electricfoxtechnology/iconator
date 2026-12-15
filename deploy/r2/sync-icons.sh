#!/usr/bin/env bash
# Upload icons/*.svg to an R2 bucket as {id}.svg with image/svg+xml.
# Does not create the bucket. Requires wrangler auth.
#
#   ICONATOR_R2_BUCKET=iconator-icons ./deploy/r2/sync-icons.sh
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BUCKET="${ICONATOR_R2_BUCKET:-}"

if [[ -z "$BUCKET" ]]; then
  echo "Set ICONATOR_R2_BUCKET to the R2 bucket name." >&2
  exit 1
fi

if [[ -x "$ROOT/node_modules/.bin/wrangler" ]]; then
  WRANGLER="$ROOT/node_modules/.bin/wrangler"
elif command -v wrangler >/dev/null 2>&1; then
  WRANGLER="$(command -v wrangler)"
else
  echo "wrangler is not on PATH. Install it with npm install -D wrangler." >&2
  exit 1
fi

export BUCKET WRANGLER
upload() {
  local svg="$1"
  local name
  name="$(basename "$svg")"
  "$WRANGLER" r2 object put "${BUCKET}/${name}" \
    --file "$svg" \
    --content-type "image/svg+xml" \
    --remote \
    >/dev/null
}
export -f upload

count=$(find "$ROOT/icons" -maxdepth 1 -name '*.svg' | wc -l | tr -d ' ')
# Modest parallelism. High -P can 500 against the R2 API.
find "$ROOT/icons" -maxdepth 1 -name '*.svg' -print0 \
  | xargs -0 -n 1 -P 4 bash -c 'upload "$0"'

echo "Uploaded ${count} SVGs to r2://${BUCKET}/"
echo "Apply CORS if hosts will fetch() SVG text:"
echo "  wrangler r2 bucket cors set ${BUCKET} --file ${ROOT}/deploy/r2/cors.json --force"
echo "Then set iconBase to the public origin, e.g. https://icons.example.com"
