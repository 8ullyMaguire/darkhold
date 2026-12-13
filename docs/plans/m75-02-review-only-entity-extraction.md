# M75-02 — review-only entity extraction (tags, characters, relationships)

**Status:** plan, 2026-12-12. Starts only after M75-01 has one live import in `works`.
Owner scope is in `docs/plans/roadmap-remaining.md`; this file is the implementation plan.

## Product outcome

A local model reads a work in overlapping chunks and proposes **tags, characters and
relationships**, with importance. Every proposal is reviewable. Nothing reaches an
authoritative table until a human accepts it. A malformed model answer is an abstention,
not a coercion. Whole-work-dependent facts (endgame ships, hidden villains, twist endings)
are not asserted from one chunk.

## What already exists (do not rebuild)

- `crates/domain/src/ai.rs`: `AiProvider`, `AiTask`, `AiRequest`, `AiAbstain`,
  `AiOutcome`, `CostQuote`, `AiConsent`, `PreReadVerdict`. `AiTask::MetadataSuggestions`
  already names the allowed task; `touches_private_text()` already treats metadata tasks as
  private. `AiAbstain::InvalidOutput(String)` is the malformed-output result.
- `crates/app/src/ai/openai.rs`: the OpenAI-compatible adapter, including Ollama. It
  already refuses to return unvalidated output; add an `extract` method rather than a
  second HTTP client.
- `crates/app/src/narration.rs::chunk_text`: UTF-8-safe sentence/whitespace chunking with
  tests (round-trip, max length, no multibyte split). Reuse the splitter, add overlap.
- `work_tags`: `status ∈ applied|suggested|rejected`, `source ∈ author|curator|imported|exchanged|inferred`,
  `role ∈ primary|secondary|background`, numeric `prominence`, `confidence`. Tag suggestions can
  be written directly with no migration.
- `work_characters.prominence ∈ protagonist|supporting|cameo|mentioned` (+ `is_pov`);
  `work_relationships.prominence ∈ primary|secondary|background`, `rel_type ∈
  romantic|platonic|familial|qpp|sexual|antagonistic|other`.
- Search already accepts `character:<name>+prominence:<tier>` and
  `relationship:<a>/<b>+type:<rel_type>+prominence:<tier>`; prove the accepted row is
  returned by those expressions, do not add a second grammar.
- `units` → `revisions.plain_text` is the text to read; `units.order_key` gives chapter order.

## Non-goals

- No auto-apply, no publication of AI tags, no ranking use. `work_tags.status='suggested'`
  and `source='inferred'` are not shown as author tags.
- No composite quality score.
- No vector store.
- No locations: there is no `location` taxonomy kind. A separate schema card must add the
  kind and the search grammar; do not smuggle locations into characters.
- No second import pipeline and no model decision about whether a work is imported.

## Design decisions

### D1 — One shared proposal table for entities, because the target tables cannot say "suggested"

`work_characters` and `work_relationships` have no `source`, `status` or `confidence`
columns. Writing AI facts there directly is the auto-apply the owner forbade. Add
`ai_entity_proposals` (migration `0222`) and keep it as the only place a character or
relationship proposal lives until review.

```sql
-- postgres/0222_ai_entity_proposals.sql (sqlite mirror uses TEXT ids and no :: casts)
CREATE TABLE ai_entity_proposals (
  id uuid PRIMARY KEY,
  work_id uuid NOT NULL REFERENCES works(id) ON DELETE CASCADE,
  kind text NOT NULL CHECK (kind IN ('character','relationship')),
  subject_name text NOT NULL,
  object_name text,
  rel_type text,
  prominence text NOT NULL,
  is_pov boolean NOT NULL DEFAULT false,
  confidence double precision NOT NULL DEFAULT 0.0,
  support_chunks bigint NOT NULL DEFAULT 0,
  evidence_json text NOT NULL DEFAULT '{}',
  model text NOT NULL,
  prompt_version text NOT NULL,
  state text NOT NULL DEFAULT 'suggested'
    CHECK (state IN ('suggested','accepted','rejected')),
  reviewed_by uuid REFERENCES accounts(id) ON DELETE SET NULL,
  reviewed_at text,
  created_at text NOT NULL,
  updated_at text NOT NULL,
  CHECK (
    (kind = 'character' AND object_name IS NULL AND rel_type IS NULL
      AND prominence IN ('protagonist','supporting','cameo','mentioned'))
    OR
    (kind = 'relationship' AND object_name IS NOT NULL AND rel_type IS NOT NULL
      AND prominence IN ('primary','secondary','background'))
  )
);
CREATE UNIQUE INDEX ai_entity_proposals_claim
  ON ai_entity_proposals (work_id, kind, subject_name, COALESCE(object_name,''), COALESCE(rel_type,''));
CREATE INDEX ai_entity_proposals_review ON ai_entity_proposals (state, work_id);
```

### D2 — Chunking is 5,500 characters with 400 characters of overlap

A 7B–8B model cannot read a whole fic. Split on the sentence/whitespace boundary used by
`narration::chunk_text`, but carry the last ~400 characters of the previous chunk into the
next so a character introduced at a boundary is seen twice. Every chunk is valid UTF-8 and
the final chunk is never dropped. Unit tests: overlap is present, no multibyte split, total
coverage, final chunk included, a text shorter than one chunk yields one chunk.

### D3 — The model returns a schema; malformed is an abstention

Add `EntityBundle` to `crates/domain/src/ai_entities.rs`:

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntityBundle {
    pub tags: Vec<TagSuggestion>,
    pub characters: Vec<CharacterSuggestion>,
    pub relationships: Vec<RelationshipSuggestion>,
}
```

`TagSuggestion { name, role, confidence }`; `CharacterSuggestion { name, prominence, is_pov,
confidence }`; `RelationshipSuggestion { a, b, rel_type, prominence, confidence }`.
`EntityBundle::validate()` rejects unknown enum values, empty names, duplicate names within
one bundle, and self-relationships; `AiAbstain::InvalidOutput(reason)` carries the reason.
The OpenAI adapter's prompt includes the exact JSON schema and `prompt_version`.

Add to `AiProvider` a default method so every existing implementation still compiles:

```rust
fn extract<'a>(&'a self, _request: &'a AiRequest)
    -> Pin<Box<dyn Future<Output = AiOutcome<EntityBundle>> + Send + 'a>> {
    Box::pin(async { Err(AiAbstain::NotConfigured) })
}
```

`OpenAiCompatible` overrides it; a provider that cannot extract abstains rather than
returning an empty bundle that looks like "nothing found".

### D4 — Aggregate across chunks by canonical name, then map importance

Aggregation key: `(kind, casefold(subject), casefold(object), rel_type)` with whitespace and
possessive suffixes normalised (`Harry's` → `harry`). A proposal's `support_chunks` is the
number of distinct chunks that named it. Deduplicate within a chunk before counting.

Mapping (deterministic, recorded in one function with a test per tier):

- Character: `protagonist` when the work's POV character or support ≥ 50% of chunks;
  `supporting` when support ≥ 2; `cameo` when support = 1 and the model said cameo;
  `mentioned` when only a name appears in another character's evidence. `is_pov` only from
  first-person narration or an explicit model POV flag, never inferred from prominence.
- Relationship: `primary` when support ≥ 50% and rel_type is romantic/familial/qpp;
  `secondary` when support ≥ 2; `background` otherwise.
- Tag: role `primary` when support ≥ 50%, `secondary` when ≥ 2, `background` otherwise;
  keep the model confidence as `work_tags.confidence` and the support count in
  `work_tags.prominence` only as the numeric weight the schema already defines.

Whole-work facts are not emitted: a relationship may be tagged `romantic` only when at
least two chunks support it, and the bundle has no field for "endgame".

### D5 — Idempotent re-runs, and an outage changes nothing

The run key is `sha256(work_id + sorted(unit revision ids) + model + prompt_version)`.
A re-run first deletes only `state='suggested'` rows for that work and model; accepted and
rejected rows survive. A provider outage (`available=false`, transport error, malformed
output) records an abstention and writes **zero** rows. Test: seed suggested/accepted rows,
run with a failing provider, assert counts and states unchanged.

### D6 — Review is the only door to authoritative tables

Routes (operator/curator, `RequireSession` + audit):
- `GET /works/{id}/suggestions` — suggested tags and entity proposals, grouped.
- `POST /works/{id}/suggestions/{proposal_id}/accept` — one proposal.
- `POST /works/{id}/suggestions/{proposal_id}/reject`.
- `POST /works/{id}/suggestions/accept` — explicit bulk accept is allowed only with an
  `ids` array; no "accept all" without naming rows.

Acceptance:
1. resolve/create `canonical_entities` for the character/relationship name(s);
2. `INSERT ... ON CONFLICT` into `work_characters` / `work_relationships` using the
   proposal's prominence and rel_type;
3. for tags, update the existing `work_tags` row from `suggested` to `applied` and keep
   `source='inferred'`; never set `source='author'`;
4. set proposal `state='accepted'`, `reviewed_by`, `reviewed_at`;
5. write a modlog row naming the operator and the proposal.
No code path calls this from the extraction handler.

## Files and order

1. `migrations/postgres/0222_ai_entity_proposals.sql` and SQLite mirror; migration test in
   `crates/db/tests/entity_proposals.rs`.
2. `crates/domain/src/ai_entities.rs` — bundle types, validation, aggregation, tier mapping;
   tests are pure and run without a provider.
3. `crates/domain/src/ai.rs` — add `EntityBundle`/`extract` default; update the `AiTask`
   test list if `EntityExtraction` is added (prefer `MetadataSuggestions`; no new variant).
4. `crates/app/src/entity_extract.rs` — chunker + aggregation + provider call, using
   `AiProvider`. Tests with a mock provider: valid, malformed, duplicate, outage, idempotent.
5. `crates/db/src/entity_proposals.rs` — insert/list/accept/reject; both engines.
6. `crates/app/src/routes/suggestions.rs` — review API and audit; route inventory entry.
7. `crates/cli/src/extract.rs` — `dh extract --work <id> --provider <name>` for a backfill;
   dry-run by default, no auto-accept.
8. `darkhold.toml.example` — `[ai]` section documented with the local Ollama base URL and
   provider consent switch; live config only when the owner enables it.

## Targeted verification matrix

| Claim | Command | Expected |
|---|---|---|
| chunk overlap, UTF-8, final chunk | `cargo test -p darkhold-domain ai_entities` | 4+ tests pass |
| malformed abstains | `cargo test -p darkhold-app entity_extract::tests::malformed` | `InvalidOutput`, zero writes |
| duplicate collapse | `...::two_chunks_one_character` | one proposal, `support_chunks=2` |
| prominence | `...::protagonist_and_cameo` | tiers exactly as table |
| relationship vocab | `...::relationship_rel_type` | allowed `rel_type`/`prominence` |
| review door | `cargo test -p darkhold-app --test suggestions` | suggested ≠ applied before accept |
| search after accept | `cargo test -p darkhold-db --test advanced_search` | `character:+prominence:` returns the row |
| outage | `...::provider_outage_changes_nothing` | row counts unchanged |

## Stop conditions

- Do not start until M75-01's live import proof exists.
- Do not enable the provider in live config without an owner `clarify` and a quoted cost.
- Do not write locations, composite scores, or public tags.

## Status 2026-12-13

Landed and tested:

- `crates/domain/src/ai_entities.rs` — 9 tests pass (chunk overlap/UTF-8, schema
  validation, duplicate collapse, support counts, tier mapping).
- `migrations/postgres/0222_ai_entity_proposals.sql` + SQLite mirror — applied
  to live PostgreSQL at 2026-12-12 21:17 UTC.
- `crates/db/src/entity_proposals.rs` — 7 tests pass, including
  `work_text_is_every_live_units_current_revision_in_order` and
  `relationship_is_written_only_by_acceptance`.
- `crates/app/src/entity_extract.rs` — 6 tests pass: malformed, unknown
  vocabulary, outage, no consent, overlap, duplicate collapse.
- `crates/domain/src/ai.rs` — 7 tests pass; `MetadataSuggestions` is a
  private-text task, so extraction requires both consents.
- `crates/app/src/entity_backfill.rs` — the only writer from a run; writes
  suggested tags and proposals, never accepts.
- `crates/app/src/routes/suggestions.rs` — list, accept/reject one, explicit-id
  bulk accept, tag accept/reject, and `POST .../suggestions/extract`. The
  extract route is disabled unless `DARKHOLD_AI_BASE_URL`,
  `DARKHOLD_AI_MODEL` and `DARKHOLD_AI_PRIVATE_TEXT_CONSENT=1` are set.
- Live: build `0.1.0+4cdb1e6e`; unauthenticated extract returns 401.

Not done:

- No live provider run: the three environment variables are not set, by the
  owner's "disabled without configuration" rule. No cost has been quoted.
- No advanced-search filter by character or relationship. The search route
  still has no such parameter; a `work_characters`/`work_relationships` filter
  is a separate search-language change.
- `OpenAiCompatible::extract`'s four adapter tests compiled but did not run:
  the app test link stalls in `folio_wait_bit_common` under host swap.
- The CLI backfill in the file list was replaced by the owner-only HTTP run
  route; no batch backfill over many works exists yet.
