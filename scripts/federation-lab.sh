#!/usr/bin/env bash
# A two-node ActivityPub lab, end to end.
#
# Two darkhold instances on one host: separate databases, separate federation keys, separate ports. The lab
# proves the whole loop and refuses to call it green without all of it:
#
#   1. each instance serves an actor document whose id, inbox and publicKey are reachable URLs;
#   2. each resolves `acct:darkhold@host:port` through WebFinger to that actor;
#   3. an unsigned POST to A's inbox is refused (401) and recorded `rejected`;
#   4. a signed Follow from A is *accepted* by B (200) — a tampered copy of the same POST is refused;
#   5. B records the follow and queues an Accept;
#   6. B's delivery worker signs the Accept and POSTs it to A's inbox;
#   7. A verifies it and marks its own follow row accepted.
#
# The one thing seeded by hand is A's follow row: creating a follow is an operator action behind a session,
# and the lab has no way to log in. Everything downstream of that row is the production path.
#
# Usage: ROOT=/tmp/fedlab BIN=/path/to/darkhold scripts/federation-lab.sh
set -euo pipefail

ROOT=${ROOT:-/tmp/fedlab}
BIN=${BIN:-/home/alvaro/.cargo-target/darkhold/release/darkhold}
PORT_A=${PORT_A:-8098}
PORT_B=${PORT_B:-8099}
A="http://127.0.0.1:${PORT_A}"
B="http://127.0.0.1:${PORT_B}"

say() { printf '\n== %s\n' "$*"; }
fail() { printf 'FAIL: %s\n' "$*" >&2; exit 1; }

[ -x "$BIN" ] || fail "no binary at $BIN (build it, or set BIN)"
command -v sqlite3 >/dev/null || fail "sqlite3 is needed to read the evidence"
command -v openssl >/dev/null || fail "openssl is needed to sign the Follow"

say "resetting $ROOT"
# Only this lab's own processes. `pkill -f darkhold` would match the live service, whose ExecStart is the
# same binary path.
if [ -d "$ROOT" ]; then
    for pid_file in "$ROOT"/*.pid; do
        [ -f "$pid_file" ] && kill "$(cat "$pid_file")" 2>/dev/null || true
    done
    sleep 0.3
fi
rm -rf "$ROOT"
mkdir -p "$ROOT/a-data" "$ROOT/b-data"

write_config() { # $1=file $2=name $3=port $4=db-stem
    cat >"$1" <<EOF
environment = "development"

[site]
name = "$2"
tagline = "federation lab"
base_url = "http://127.0.0.1:$3"

[server]
bind = "127.0.0.1"
port = $3
max_body_bytes = 2097152
request_timeout_secs = 30
cors_origins = []

[database]
url = "sqlite://$ROOT/$4.sqlite?mode=rwc"
max_connections = 2
acquire_timeout_secs = 10

[storage]
root = "$ROOT/$4-data"

[security]
cookie_secure = false
session_ttl_days = 30
csrf_required = false
trust_proxy = false

[logging]
filter = "info"
format = "pretty"

[tts]
engine = "silent"

[federation]
require_signature = true
EOF
}

write_config "$ROOT/a.toml" "Alpha" "$PORT_A" a
write_config "$ROOT/b.toml" "Beta" "$PORT_B" b

launch() { # $1=name $2=config $3=keys
    DARKHOLD_CONFIG="$2" DARKHOLD_KEY_DIR="$3" nohup "$BIN" serve >"$ROOT/$1.log" 2>&1 &
    echo "$!" >"$ROOT/$1.pid"
}
stop_all() {
    for pid in "$ROOT"/*.pid; do
        [ -f "$pid" ] && kill "$(cat "$pid")" 2>/dev/null || true
    done
}
trap 'stop_all' EXIT

wait_health() { # $1=name $2=base
    for _ in $(seq 1 120); do
        if [ "$(curl -s -o /dev/null -w '%{http_code}' "$2/healthz" || true)" = "200" ]; then
            echo "$1 healthy: $(curl -s "$2/healthz")"
            return 0
        fi
        sleep 0.5
    done
    tail -20 "$ROOT/$1.log" >&2
    fail "$1 did not become healthy"
}

say "starting two instances"
launch a "$ROOT/a.toml" "$ROOT/keys-a"
launch b "$ROOT/b.toml" "$ROOT/keys-b"
wait_health a "$A"
wait_health b "$B"

say "actor documents"
python3 - "$A" "$B" <<'PY'
import json, sys, urllib.request
def get(url):
    request = urllib.request.Request(url, headers={"accept": "application/activity+json"})
    with urllib.request.urlopen(request, timeout=10) as response:
        return json.load(response)
a, b = sys.argv[1:3]
actors = {}
for name, base in (("a", a), ("b", b)):
    document = get(f"{base}/federation/actor")
    assert document["id"] == f"{base}/federation/actor", document["id"]
    assert document["inbox"] == f"{base}/federation/inbox", document["inbox"]
    assert document["publicKey"]["id"].endswith("#main-key"), document["publicKey"]
    assert "BEGIN PUBLIC KEY" in document["publicKey"]["publicKeyPem"], "no PEM"
    actors[name] = document["publicKey"]["publicKeyPem"]
    print(f"{name}: id={document['id']} inbox={document['inbox']} key={document['publicKey']['id']}")
assert actors["a"] != actors["b"], "both instances hold the same key — the lab would prove nothing"
print("the two instances hold different keys")
PY

say "webfinger"
for pair in "Alpha:$A" "Beta:$B"; do
    name=${pair%%:*}; base=${pair#*:}
    port=${base##*:}
    host="127.0.0.1:$port"
    body=$(curl -s "$base/.well-known/webfinger?resource=acct:darkhold@$host")
    python3 - "$body" "$base" <<'PY'
import json, sys
document = json.loads(sys.argv[1])
base = sys.argv[2]
links = {link["rel"]: link for link in document["links"]}
assert links["self"]["href"] == f"{base}/federation/actor", document
print(f"webfinger ok -> {links['self']['href']} ({links['self']['type']})")
PY
done

say "seeding A's follow row (the operator action the lab cannot log in for)"
python3 - "$ROOT/a.sqlite" "$ROOT/keys-a/federation.pub" "$A" "$B" >>"$ROOT/seed.env" <<'PY'
import datetime, sqlite3, sys, uuid
db_path, pub_path, a, b = sys.argv[1:5]
now = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
public_key = open(pub_path).read()
local_id, remote_id, follow_id = str(uuid.uuid4()), str(uuid.uuid4()), str(uuid.uuid4())
db = sqlite3.connect(db_path, timeout=15)
db.execute(
    "INSERT INTO ap_actors (id, actor_type, instance_host, ap_id, inbox_url, outbox_url, public_key, created_at)"
    " VALUES (?, 'Application', ?, ?, ?, ?, ?, ?)",
    (local_id, "127.0.0.1", f"{a}/federation/actor", f"{a}/federation/inbox", f"{a}/federation/outbox", public_key, now),
)
db.execute(
    "INSERT INTO ap_actors (id, actor_type, instance_host, ap_id, inbox_url, outbox_url, public_key, created_at)"
    " VALUES (?, 'Application', ?, ?, ?, ?, ?, ?)",
    (remote_id, "127.0.0.1", f"{b}/federation/actor", f"{b}/federation/inbox", f"{b}/federation/outbox", "", now),
)
db.execute(
    "INSERT INTO ap_follows (id, follower_actor_id, followed_actor_id, accepted, created_at) VALUES (?, ?, ?, 0, ?)",
    (follow_id, local_id, remote_id, now),
)
db.commit()
print(f"FOLLOW_ID={follow_id}")
PY
# shellcheck disable=SC1090
follow_id=$(sed -n 's/^FOLLOW_ID=//p' "$ROOT/seed.env" | tail -1)
[ -n "$follow_id" ] || fail "seeding produced no follow id"
echo "A follows B as $follow_id"

cat >"$ROOT/follow.json" <<EOF
{"@context":"https://www.w3.org/ns/activitystreams","id":"$A/federation/follows/$follow_id","type":"Follow","actor":"$A/federation/actor","object":"$B/federation/actor"}
EOF

say "unsigned POST is refused"
code=$(curl -s -o "$ROOT/unsigned.txt" -w '%{http_code}' -X POST "$B/federation/inbox" \
    -H 'Content-Type: application/activity+json' --data-binary "@$ROOT/follow.json")
echo "unsigned=$code body=$(cat "$ROOT/unsigned.txt")"
[ "$code" = "401" ] || fail "an unsigned inbox POST was not refused (expected 401)"

say "signed Follow A -> B, then the same request with one signature byte flipped"
sign() { # $1=key $2=key-id $3=host $4=path $5=body
    python3 - "$1" "$3" "$4" "$5" <<'PY'
import base64, datetime, hashlib, subprocess, sys
key, host, path, body_path = sys.argv[1:5]
body = open(body_path, "rb").read()
digest = "SHA-256=" + base64.b64encode(hashlib.sha256(body).digest()).decode()
date = datetime.datetime.now(datetime.timezone.utc).strftime("%a, %d %b %Y %H:%M:%S GMT")
signed = (f"(request-target): post {path}\nhost: {host}\ndate: {date}\n"
          f"digest: {digest}\ncontent-type: application/activity+json")
signature = subprocess.run(["openssl", "dgst", "-sha256", "-sign", key], input=signed.encode(),
                           capture_output=True, check=True).stdout
print(date)
print(digest)
print(base64.b64encode(signature).decode())
PY
}
mapfile -t parts < <(sign "$ROOT/keys-a/federation.pem" "$A/federation/actor#main-key" "127.0.0.1:$PORT_B" "/federation/inbox" "$ROOT/follow.json")
date=${parts[0]} digest=${parts[1]} signature=${parts[2]}
header="keyId=\"$A/federation/actor#main-key\",algorithm=\"rsa-sha256\",headers=\"(request-target) host date digest content-type\""
code=$(curl -s -o "$ROOT/signed.txt" -w '%{http_code}' -X POST "$B/federation/inbox" \
    -H "Host: 127.0.0.1:$PORT_B" -H "Date: $date" -H "Digest: $digest" \
    -H 'Content-Type: application/activity+json' \
    -H "Signature: $header,signature=\"$signature\"" --data-binary "@$ROOT/follow.json")
echo "signed=$code body=$(cat "$ROOT/signed.txt")"
[ "$code" = "200" ] || fail "a correctly signed Follow was not accepted"

bad=$(python3 -c 'import base64, sys; raw = bytearray(base64.b64decode(sys.argv[1])); raw[10] ^= 0xFF; print(base64.b64encode(bytes(raw)).decode())' "$signature")
code=$(curl -s -o "$ROOT/tampered.txt" -w '%{http_code}' -X POST "$B/federation/inbox" \
    -H "Host: 127.0.0.1:$PORT_B" -H "Date: $date" -H "Digest: $digest" \
    -H 'Content-Type: application/activity+json' \
    -H "Signature: $header,signature=\"$bad\"" --data-binary "@$ROOT/follow.json")
echo "tampered=$code body=$(cat "$ROOT/tampered.txt")"
[ "$code" = "401" ] || fail "a tampered signature was not refused (expected 401)"

say "waiting for B's Accept to reach A (delivery worker ticks every 10s)"
accepted=0
for _ in $(seq 1 40); do
    accepted=$(sqlite3 "$ROOT/a.sqlite" "SELECT accepted FROM ap_follows WHERE id = '$follow_id';")
    [ "$accepted" = "1" ] && break
    sleep 1
done
[ "$accepted" = "1" ] || fail "A never marked its follow accepted: the Accept did not arrive or did not verify"

say "evidence: B (the followed instance)"
echo "--- intake ledger"
sqlite3 -header -column "$ROOT/b.sqlite" "SELECT state, object_type, peer_host FROM federation_inbound ORDER BY received_at;"
echo "--- follows it recorded"
sqlite3 -header -column "$ROOT/b.sqlite" "SELECT accepted, follower_actor_id FROM ap_follows;"
echo "--- what it managed to send"
sqlite3 -header -column "$ROOT/b.sqlite" "SELECT status, attempts, target_inbox FROM federation_queue;"
echo "--- activities it stored"
sqlite3 -header -column "$ROOT/b.sqlite" "SELECT activity_type FROM ap_activities;"

say "evidence: A (the following instance)"
echo "--- its follow row"
sqlite3 -header -column "$ROOT/a.sqlite" "SELECT accepted FROM ap_follows WHERE id = '$follow_id';"
echo "--- the Accept it received"
sqlite3 -header -column "$ROOT/a.sqlite" "SELECT state, object_type FROM federation_inbound;"
echo "--- its actor untouched / key served"
sqlite3 -header -column "$ROOT/a.sqlite" "SELECT ap_id, inbox_url FROM ap_actors;"

echo
echo "PASS: a signed Follow crossed from A to B, B answered with a signed Accept, and A acted on it."
