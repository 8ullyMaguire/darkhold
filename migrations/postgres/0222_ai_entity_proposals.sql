-- 0222: review-only entity proposals (M75-02). PostgreSQL arm.
--
-- Characters and relationships have authoritative tables but no `source`,
-- `status` or `confidence` columns, so an AI proposal cannot live there without
-- becoming an auto-applied fact. This table is the only place a proposal lives
-- until a human accepts it. Nothing in the extraction path writes the
-- authoritative tables.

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
