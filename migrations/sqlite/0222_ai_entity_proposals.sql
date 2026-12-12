-- 0222: review-only entity proposals (M75-02). SQLite arm.
--
-- Mirrors the PostgreSQL arm: ids are TEXT, booleans are INTEGER, and there
-- are no :: casts. The same CHECK and unique claim index make both engines
-- reject the same malformed proposal.

CREATE TABLE ai_entity_proposals (
  id TEXT PRIMARY KEY,
  work_id TEXT NOT NULL REFERENCES works(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('character','relationship')),
  subject_name TEXT NOT NULL,
  object_name TEXT,
  rel_type TEXT,
  prominence TEXT NOT NULL,
  is_pov INTEGER NOT NULL DEFAULT 0,
  confidence REAL NOT NULL DEFAULT 0.0,
  support_chunks INTEGER NOT NULL DEFAULT 0,
  evidence_json TEXT NOT NULL DEFAULT '{}',
  model TEXT NOT NULL,
  prompt_version TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT 'suggested'
    CHECK (state IN ('suggested','accepted','rejected')),
  reviewed_by TEXT REFERENCES accounts(id) ON DELETE SET NULL,
  reviewed_at TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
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
