#!/usr/bin/env bash
# M75-01 live proof: queue one backlog row through the real CLI and the real worker,
# then read the materialised work back from PostgreSQL.
#
# Usage: scripts/m75-01-live-import.sh [sb|sv|qq] [limit]
# Requires the release `dh` at DH_BIN (default target/release/dh) and passwordless
# `sudo -u postgres psql` on the host.
set -euo pipefail

SOURCE="${1:-sb}"
LIMIT="${2:-1}"
ACCOUNT="5a27d3ae-da14-4447-b035-d55e0b8e9544"
DH_BIN="${DH_BIN:-$(git rev-parse --show-toplevel)/target/release/dh}"
DB=(sudo -u postgres psql -d darkhold -P pager=off -F $'\t' -tA)

echo "== enqueue source=$SOURCE limit=$LIMIT"
"$DH_BIN" archive \
  --db-url 'postgresql:///darkhold?host=/run/postgresql' \
  --account "$ACCOUNT" \
  backlog --source "$SOURCE" --limit "$LIMIT" --yes

# The newest import job for this source is the one just queued. Its source_url is
# the stable key to the library item; the import id is the stable key to the job.
read -r IMPORT_ID JOB_ID SOURCE_URL < <(
  "${DB[@]}" -c "select id, job_id, source_url from import_jobs
                  where source_key = '$SOURCE'
                  order by created_at desc, id desc limit 1"
)
echo "import_id=$IMPORT_ID job_id=$JOB_ID source_url=$SOURCE_URL"

for _ in $(seq 1 120); do
  STATE=$("${DB[@]}" -c "select state from import_jobs where id = '$IMPORT_ID'")
  case "$STATE" in
    completed|failed|cancelled) break ;;
  esac
  sleep 2
done
echo "import_state=$STATE"

"${DB[@]}" -c "select li.id as library_item_id, li.work_id, w.title,
                      (select count(*) from units u where u.work_id = w.id) as units
                 from library_items li
                 left join works w on w.id = li.work_id
                where li.source_url = '$SOURCE_URL'"

"${DB[@]}" -c "select id, state, progress_permille, last_error
                 from jobs where id = '$JOB_ID'"
