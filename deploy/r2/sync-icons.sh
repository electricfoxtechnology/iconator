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

if ! command -v wrangler >/dev/null 2>&1; then
  echo "wrangler is not on PATH. Install it with npm install -D wrangler." >&2
  exit 1
fi

count=0
for svg in "$ROOT"/icons/*.svg; do
  name="$(basename "$svg")"
  wrangler r2 object put "${BUCKET}/${name}" \
    --file "$svg" \
    --content-type "image/svg+xml"
  count=$((count + 1))
done

echo "Uploaded ${count} SVGs to r2://${BUCKET}/"
echo "Apply CORS if hosts will fetch() SVG text:"
echo "  wrangler r2 bucket cors set ${BUCKET} --file ${ROOT}/deploy/r2/cors.json --force"
echo "Then set iconBase to the public origin, e.g. https://icons.example.com"
