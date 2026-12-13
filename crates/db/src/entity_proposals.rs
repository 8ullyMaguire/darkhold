//! Review-only entity proposals and suggested tags (M75-02).
//!
//! Two paths, deliberately different:
//!
//! * **Tags** can carry their own provenance in `work_tags` (`status =
//!   'suggested'`, `source = 'inferred'`), so a suggestion is a row that is
//!   visible to review but not shown as an author tag.
//! * **Characters and relationships** cannot: their tables have no `source`
//!   or `status` columns. They live in `ai_entity_proposals` until a human
//!   accepts one, and only [`accept_entity_proposal`] writes the authoritative
//!   table. There is no function here that writes `work_characters` or
//!   `work_relationships` from model output.
//!
//! Acceptance is idempotent: re-accepting an accepted proposal is a no-op, and
//! rejecting an accepted proposal is refused rather than silently reversing a
//! human decision.

use anyhow::Result;
use sqlx::FromRow;

use crate::taxonomy;
use crate::{Backend, Database};

/// One proposal as the extraction pipeline produced it.
#[derive(Debug, Clone, PartialEq)]
pub struct ProposalInput {
    /// The work the proposal is about.
    pub work_id: String,
    /// `character` or `relationship`.
    pub kind: String,
    /// The character's name, or one side of the relationship.
    pub subject_name: String,
    /// The other side, for a relationship.
    pub object_name: Option<String>,
    /// The relationship kind, for a relationship.
    pub rel_type: Option<String>,
    /// The mapped tier.
    pub prominence: String,
    /// Whether the model marked this character as POV.
    pub is_pov: bool,
    /// The model's confidence, 0..=1.
    pub confidence: f64,
    /// Distinct chunks that supported it.
    pub support_chunks: i64,
    /// JSON evidence, kept opaque to this layer.
    pub evidence_json: String,
    /// The provider that answered.
    pub model: String,
    /// The prompt version used.
    pub prompt_version: String,
}

/// A stored proposal.
#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct EntityProposal {
    /// Identifier.
    pub id: String,
    /// The work.
    pub work_id: String,
    /// `character` or `relationship`.
    pub kind: String,
    /// Subject name.
    pub subject_name: String,
    /// Other side, if any.
    pub object_name: Option<String>,
    /// Relationship kind, if any.
    pub rel_type: Option<String>,
    /// Tier.
    pub prominence: String,
    /// POV marker, decoded as `0`/`1` on both engines.
    pub is_pov: i64,
    /// Confidence.
    pub confidence: f64,
    /// Distinct chunks.
    pub support_chunks: i64,
    /// Evidence JSON.
    pub evidence_json: String,
    /// Provider.
    pub model: String,
    /// Prompt version.
    pub prompt_version: String,
    /// `suggested`, `accepted` or `rejected`.
    pub state: String,
    /// Reviewer, if any.
    pub reviewed_by: Option<String>,
    /// Review time, if any.
    pub reviewed_at: Option<String>,
    /// Created.
    pub created_at: String,
    /// Updated.
    pub updated_at: String,
}

const COLUMNS: &str = "id, work_id::text AS work_id, kind, subject_name, object_name, rel_type, \
                       prominence, is_pov::bigint AS is_pov, confidence, support_chunks, \
                       evidence_json, model, prompt_version, state, reviewed_by::text AS reviewed_by, \
                       reviewed_at, created_at, updated_at";

const COLUMNS_SQLITE: &str = "id, work_id AS work_id, kind, subject_name, object_name, rel_type, \
                              prominence, is_pov, confidence, support_chunks, evidence_json, model, \
                              prompt_version, state, reviewed_by, reviewed_at, created_at, updated_at";

/// Insert suggestions, preserving every accepted or rejected row.
///
/// The claim key is `(work, kind, subject, object, rel_type)`. A re-run
/// updates an existing **suggested** row's support and confidence; it never
/// touches an accepted or rejected one, because a human decision outranks a
/// newer model answer.
pub async fn insert_suggestions(db: &Database, proposals: &[ProposalInput]) -> Result<usize> {
    let mut written = 0;
    for proposal in proposals {
        let id = uuid::Uuid::new_v4().to_string();
        let now = crate::identity::now_rfc3339();
        let insert_sql = db.sql(
            "INSERT INTO ai_entity_proposals \
             (id, work_id, kind, subject_name, object_name, rel_type, prominence, is_pov, \
              confidence, support_chunks, evidence_json, model, prompt_version, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT DO NOTHING",
            "INSERT INTO ai_entity_proposals \
             (id, work_id, kind, subject_name, object_name, rel_type, prominence, is_pov, \
              confidence, support_chunks, evidence_json, model, prompt_version, created_at, updated_at) \
             VALUES (?::uuid, ?::uuid, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT DO NOTHING",
        );
        let inserted = match db.backend() {
            Backend::Sqlite => sqlx::query(&insert_sql)
                .bind(&id)
                .bind(&proposal.work_id)
                .bind(&proposal.kind)
                .bind(&proposal.subject_name)
                .bind(&proposal.object_name)
                .bind(&proposal.rel_type)
                .bind(&proposal.prominence)
                .bind(i64::from(proposal.is_pov))
                .bind(proposal.confidence)
                .bind(proposal.support_chunks)
                .bind(&proposal.evidence_json)
                .bind(&proposal.model)
                .bind(&proposal.prompt_version)
                .bind(&now)
                .bind(&now)
                .execute(db.sqlite_pool().expect("sqlite"))
                .await?
                .rows_affected(),
            Backend::Postgres => sqlx::query(&insert_sql)
                .bind(&id)
                .bind(&proposal.work_id)
                .bind(&proposal.kind)
                .bind(&proposal.subject_name)
                .bind(&proposal.object_name)
                .bind(&proposal.rel_type)
                .bind(&proposal.prominence)
                .bind(i64::from(proposal.is_pov))
                .bind(proposal.confidence)
                .bind(proposal.support_chunks)
                .bind(&proposal.evidence_json)
                .bind(&proposal.model)
                .bind(&proposal.prompt_version)
                .bind(&now)
                .bind(&now)
                .execute(db.postgres_pool().expect("postgres"))
                .await?
                .rows_affected(),
        };

        // SQLite cannot name the expression index in an ON CONFLICT target, so
        // the update is separate on both engines; doing it this way also means
        // the same SQL shape carries the state guard.
        let update_sql = db.sql(
            "UPDATE ai_entity_proposals SET confidence = ?, support_chunks = ?, evidence_json = ?, \
             model = ?, prompt_version = ?, updated_at = ? \
             WHERE work_id = ? AND kind = ? AND subject_name = ? \
               AND COALESCE(object_name, '') = COALESCE(?, '') \
               AND COALESCE(rel_type, '') = COALESCE(?, '') \
               AND state = 'suggested'",
            "UPDATE ai_entity_proposals SET confidence = ?, support_chunks = ?, evidence_json = ?, \
             model = ?, prompt_version = ?, updated_at = ? \
             WHERE work_id = ?::uuid AND kind = ? AND subject_name = ? \
               AND COALESCE(object_name, '') = COALESCE(?, '') \
               AND COALESCE(rel_type, '') = COALESCE(?, '') \
               AND state = 'suggested'",
        );
        let updated = match db.backend() {
            Backend::Sqlite => sqlx::query(&update_sql)
                .bind(proposal.confidence)
                .bind(proposal.support_chunks)
                .bind(&proposal.evidence_json)
                .bind(&proposal.model)
                .bind(&proposal.prompt_version)
                .bind(&now)
                .bind(&proposal.work_id)
                .bind(&proposal.kind)
                .bind(&proposal.subject_name)
                .bind(&proposal.object_name)
                .bind(&proposal.rel_type)
                .execute(db.sqlite_pool().expect("sqlite"))
                .await?
                .rows_affected(),
            Backend::Postgres => sqlx::query(&update_sql)
                .bind(proposal.confidence)
                .bind(proposal.support_chunks)
                .bind(&proposal.evidence_json)
                .bind(&proposal.model)
                .bind(&proposal.prompt_version)
                .bind(&now)
                .bind(&proposal.work_id)
                .bind(&proposal.kind)
                .bind(&proposal.subject_name)
                .bind(&proposal.object_name)
                .bind(&proposal.rel_type)
                .execute(db.postgres_pool().expect("postgres"))
                .await?
                .rows_affected(),
        };
        written += usize::from(inserted > 0 || updated > 0);
    }
    Ok(written)
}

/// List proposals for a work, optionally filtered by state.
pub async fn list_for_work(
    db: &Database,
    work_id: &str,
    state: Option<&str>,
) -> Result<Vec<EntityProposal>> {
    let (sqlite, postgres) = match state {
        Some(_) => (
            format!(
                "SELECT {COLUMNS_SQLITE} FROM ai_entity_proposals \
                 WHERE work_id = ? AND state = ? \
                 ORDER BY support_chunks DESC, kind, subject_name"
            ),
            format!(
                "SELECT {COLUMNS} FROM ai_entity_proposals \
                 WHERE work_id::text = ? AND state = ? \
                 ORDER BY support_chunks DESC, kind, subject_name"
            ),
        ),
        None => (
            format!(
                "SELECT {COLUMNS_SQLITE} FROM ai_entity_proposals \
                 WHERE work_id = ? \
                 ORDER BY support_chunks DESC, kind, subject_name"
            ),
            format!(
                "SELECT {COLUMNS} FROM ai_entity_proposals \
                 WHERE work_id::text = ? \
                 ORDER BY support_chunks DESC, kind, subject_name"
            ),
        ),
    };
    match db.backend() {
        Backend::Sqlite => {
            let mut query = sqlx::query_as::<_, EntityProposal>(&sqlite).bind(work_id);
            if let Some(state) = state {
                query = query.bind(state);
            }
            Ok(query.fetch_all(db.sqlite_pool().expect("sqlite")).await?)
        }
        Backend::Postgres => {
            let mut query = sqlx::query_as::<_, EntityProposal>(&postgres).bind(work_id);
            if let Some(state) = state {
                query = query.bind(state);
            }
            Ok(query
                .fetch_all(db.postgres_pool().expect("postgres"))
                .await?)
        }
    }
}

/// Load one proposal.
pub async fn get(db: &Database, id: &str) -> Result<Option<EntityProposal>> {
    let sqlite = format!("SELECT {COLUMNS_SQLITE} FROM ai_entity_proposals WHERE id = ?");
    let postgres = format!("SELECT {COLUMNS} FROM ai_entity_proposals WHERE id = ?");
    let sql = db.sql(&sqlite, &postgres);
    match db.backend() {
        Backend::Sqlite => Ok(sqlx::query_as::<_, EntityProposal>(&sql)
            .bind(id)
            .fetch_optional(db.sqlite_pool().expect("sqlite"))
            .await?),
        Backend::Postgres => Ok(sqlx::query_as::<_, EntityProposal>(&sql)
            .bind(id)
            .fetch_optional(db.postgres_pool().expect("postgres"))
            .await?),
    }
}

/// Accept one proposal, writing the authoritative row.
///
/// This is the only function in the crate that turns a proposal into a
/// `work_characters` or `work_relationships` row. The extraction path never
/// calls it; a review route does, after a human names the proposal.
pub async fn accept_entity_proposal(
    db: &Database,
    proposal_id: &str,
    reviewer_account_id: &str,
) -> Result<EntityProposal> {
    let Some(proposal) = get(db, proposal_id).await? else {
        anyhow::bail!("proposal {proposal_id} not found");
    };
    match proposal.state.as_str() {
        "accepted" => return Ok(proposal),
        "rejected" => anyhow::bail!("proposal {proposal_id} was rejected"),
        "suggested" => {}
        other => anyhow::bail!("proposal {proposal_id} has unknown state {other:?}"),
    }

    match proposal.kind.as_str() {
        "character" => {
            let node = ensure_node(db, "character", &proposal.subject_name).await?;
            let sql = db.sql(
                "INSERT INTO work_characters (work_id, character_node_id, prominence, is_pov, added_at) \
                 VALUES (?, ?, ?, ?, ?) \
                 ON CONFLICT (work_id, character_node_id) DO UPDATE SET \
                   prominence = excluded.prominence, is_pov = excluded.is_pov",
                "INSERT INTO work_characters (work_id, character_node_id, prominence, is_pov, added_at) \
                 VALUES (?::uuid, ?, ?, ?, ?) \
                 ON CONFLICT (work_id, character_node_id) DO UPDATE SET \
                   prominence = excluded.prominence, is_pov = excluded.is_pov",
            );
            let now = crate::identity::now_rfc3339();
            match db.backend() {
                Backend::Sqlite => {
                    sqlx::query(&sql)
                        .bind(&proposal.work_id)
                        .bind(&node)
                        .bind(&proposal.prominence)
                        .bind(i64::from(proposal.is_pov))
                        .bind(&now)
                        .execute(db.sqlite_pool().expect("sqlite"))
                        .await?;
                }
                Backend::Postgres => {
                    sqlx::query(&sql)
                        .bind(&proposal.work_id)
                        .bind(&node)
                        .bind(&proposal.prominence)
                        .bind(i64::from(proposal.is_pov))
                        .bind(&now)
                        .execute(db.postgres_pool().expect("postgres"))
                        .await?;
                }
            }
        }
        "relationship" => {
            let object = proposal
                .object_name
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("relationship proposal has no other side"))?;
            let rel_type = proposal
                .rel_type
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("relationship proposal has no rel_type"))?;
            let label = format!("{}/{}", proposal.subject_name, object);
            let node = ensure_node(db, "relationship", &label).await?;
            let sql = db.sql(
                "INSERT INTO work_relationships \
                 (id, work_id, relationship_node_id, rel_type, prominence, label, added_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?) \
                 ON CONFLICT (work_id, relationship_node_id, rel_type) DO UPDATE SET \
                   prominence = excluded.prominence, label = excluded.label",
                "INSERT INTO work_relationships \
                 (id, work_id, relationship_node_id, rel_type, prominence, label, added_at) \
                 VALUES (?, ?::uuid, ?, ?, ?, ?, ?) \
                 ON CONFLICT (work_id, relationship_node_id, rel_type) DO UPDATE SET \
                   prominence = excluded.prominence, label = excluded.label",
            );
            let now = crate::identity::now_rfc3339();
            let id = uuid::Uuid::new_v4().to_string();
            match db.backend() {
                Backend::Sqlite => {
                    sqlx::query(&sql)
                        .bind(&id)
                        .bind(&proposal.work_id)
                        .bind(&node)
                        .bind(rel_type)
                        .bind(&proposal.prominence)
                        .bind(&label)
                        .bind(&now)
                        .execute(db.sqlite_pool().expect("sqlite"))
                        .await?;
                }
                Backend::Postgres => {
                    sqlx::query(&sql)
                        .bind(&id)
                        .bind(&proposal.work_id)
                        .bind(&node)
                        .bind(rel_type)
                        .bind(&proposal.prominence)
                        .bind(&label)
                        .bind(&now)
                        .execute(db.postgres_pool().expect("postgres"))
                        .await?;
                }
            }
        }
        other => anyhow::bail!("unknown proposal kind {other:?}"),
    }

    mark_reviewed(db, proposal_id, "accepted", reviewer_account_id).await?;
    get(db, proposal_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("proposal disappeared after acceptance"))
}

/// Reject a suggested proposal.
pub async fn reject_entity_proposal(
    db: &Database,
    proposal_id: &str,
    reviewer_account_id: &str,
) -> Result<EntityProposal> {
    let Some(proposal) = get(db, proposal_id).await? else {
        anyhow::bail!("proposal {proposal_id} not found");
    };
    match proposal.state.as_str() {
        "rejected" => return Ok(proposal),
        "accepted" => anyhow::bail!("proposal {proposal_id} was already accepted"),
        "suggested" => {}
        other => anyhow::bail!("proposal {proposal_id} has unknown state {other:?}"),
    }
    mark_reviewed(db, proposal_id, "rejected", reviewer_account_id).await?;
    get(db, proposal_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("proposal disappeared after rejection"))
}

async fn mark_reviewed(
    db: &Database,
    proposal_id: &str,
    state: &str,
    reviewer_account_id: &str,
) -> Result<()> {
    let now = crate::identity::now_rfc3339();
    let sql = db.sql(
        "UPDATE ai_entity_proposals SET state = ?, reviewed_by = ?, reviewed_at = ?, updated_at = ? \
         WHERE id = ? AND state = 'suggested'",
        "UPDATE ai_entity_proposals SET state = ?, reviewed_by = ?::uuid, reviewed_at = ?, updated_at = ? \
         WHERE id = ? AND state = 'suggested'",
    );
    match db.backend() {
        Backend::Sqlite => {
            sqlx::query(&sql)
                .bind(state)
                .bind(reviewer_account_id)
                .bind(&now)
                .bind(&now)
                .bind(proposal_id)
                .execute(db.sqlite_pool().expect("sqlite"))
                .await?;
        }
        Backend::Postgres => {
            sqlx::query(&sql)
                .bind(state)
                .bind(reviewer_account_id)
                .bind(&now)
                .bind(&now)
                .bind(proposal_id)
                .execute(db.postgres_pool().expect("postgres"))
                .await?;
        }
    }
    Ok(())
}

/// The text an extraction run may read: every live unit's current revision,
/// in reading order.
///
/// **This is author text.** It is returned only to a caller that has already
/// passed the private-text consent check; the store does not decide consent.
pub async fn work_text(db: &Database, work_id: &str) -> Result<String> {
    let sql = db.sql(
        "SELECT r.plain_text FROM units u \
         JOIN revisions r ON r.id = u.current_revision_id \
         WHERE u.work_id = ? AND u.deleted_at IS NULL \
         ORDER BY u.order_key, u.id",
        "SELECT r.plain_text FROM units u \
         JOIN revisions r ON r.id = u.current_revision_id \
         WHERE u.work_id = ?::uuid AND u.deleted_at IS NULL \
         ORDER BY u.order_key, u.id",
    );
    let rows: Vec<(String,)> = match db.backend() {
        Backend::Sqlite => {
            sqlx::query_as(&sql)
                .bind(work_id)
                .fetch_all(db.sqlite_pool().expect("sqlite"))
                .await?
        }
        Backend::Postgres => {
            sqlx::query_as(&sql)
                .bind(work_id)
                .fetch_all(db.postgres_pool().expect("postgres"))
                .await?
        }
    };
    Ok(rows
        .into_iter()
        .map(|(text,)| text)
        .collect::<Vec<_>>()
        .join("\n\n"))
}

/// Find or create a canonical node without ever creating a duplicate.
async fn ensure_node(db: &Database, kind: &str, canonical: &str) -> Result<String> {
    let norm = taxonomy::canonical_form(canonical);
    if let Some(id) = taxonomy::node_id_by_norm(db, kind, &norm).await? {
        return Ok(id);
    }
    match taxonomy::create_node(db, kind, canonical).await {
        Ok(node) => Ok(node.id),
        Err(error) => {
            // A concurrent reviewer may have created the same node between the
            // lookup and the insert. Re-read before reporting the race.
            if let Some(id) = taxonomy::node_id_by_norm(db, kind, &norm).await? {
                Ok(id)
            } else {
                Err(error)
            }
        }
    }
}

/// A tag suggestion as a reviewer needs to see it.
#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct SuggestedTag {
    /// The tag node.
    pub node_id: String,
    /// The human-readable name.
    pub name: String,
    /// primary, secondary or background.
    pub role: String,
    /// Endorsement weight.
    pub prominence: i64,
    /// The model's confidence.
    pub confidence: f64,
    /// When the suggestion was written.
    pub added_at: String,
}

/// List suggested, inferred tags for a work.
///
/// This is a read for review. An applied tag from any source is not returned:
/// a reviewer's queue is only the things nobody has decided yet.
pub async fn list_suggested_tags(db: &Database, work_id: &str) -> Result<Vec<SuggestedTag>> {
    let sql = db.sql(
        "SELECT wt.node_id, ce.canonical AS name, wt.role, wt.prominence, wt.confidence, wt.added_at \
         FROM work_tags wt JOIN canonical_entities ce ON ce.id = wt.node_id \
         WHERE wt.work_id = ? AND wt.status = 'suggested' AND wt.source = 'inferred' \
         ORDER BY wt.prominence DESC, ce.canonical",
        "SELECT wt.node_id, ce.canonical AS name, wt.role, wt.prominence::bigint AS prominence, \
                wt.confidence, wt.added_at \
         FROM work_tags wt JOIN canonical_entities ce ON ce.id = wt.node_id \
         WHERE wt.work_id = ?::uuid AND wt.status = 'suggested' AND wt.source = 'inferred' \
         ORDER BY wt.prominence DESC, ce.canonical",
    );
    match db.backend() {
        Backend::Sqlite => Ok(sqlx::query_as::<_, SuggestedTag>(&sql)
            .bind(work_id)
            .fetch_all(db.sqlite_pool().expect("sqlite"))
            .await?),
        Backend::Postgres => Ok(sqlx::query_as::<_, SuggestedTag>(&sql)
            .bind(work_id)
            .fetch_all(db.postgres_pool().expect("postgres"))
            .await?),
    }
}

/// Insert a suggested tag, preserving any real author/curator assertion.
pub async fn suggest_tag(
    db: &Database,
    work_id: &str,
    node_id: &str,
    role: &str,
    confidence: f64,
    prominence: i64,
) -> Result<bool> {
    let now = crate::identity::now_rfc3339();
    let sql = db.sql(
        "INSERT INTO work_tags \
         (work_id, node_id, prominence, added_at, role, source, confidence, status) \
         VALUES (?, ?, ?, ?, ?, 'inferred', ?, 'suggested') \
         ON CONFLICT (work_id, node_id) DO NOTHING",
        "INSERT INTO work_tags \
         (work_id, node_id, prominence, added_at, role, source, confidence, status) \
         VALUES (?::uuid, ?, ?, ?, ?, 'inferred', ?, 'suggested') \
         ON CONFLICT (work_id, node_id) DO NOTHING",
    );
    let affected = match db.backend() {
        Backend::Sqlite => sqlx::query(&sql)
            .bind(work_id)
            .bind(node_id)
            .bind(prominence)
            .bind(&now)
            .bind(role)
            .bind(confidence)
            .execute(db.sqlite_pool().expect("sqlite"))
            .await?
            .rows_affected(),
        Backend::Postgres => sqlx::query(&sql)
            .bind(work_id)
            .bind(node_id)
            .bind(prominence)
            .bind(&now)
            .bind(role)
            .bind(confidence)
            .execute(db.postgres_pool().expect("postgres"))
            .await?
            .rows_affected(),
    };
    Ok(affected > 0)
}

/// Accept a suggested tag. Only an inferred suggestion can move; an author tag
/// is not a suggestion and cannot be accepted into existence.
pub async fn accept_tag(db: &Database, work_id: &str, node_id: &str) -> Result<bool> {
    let sql = db.sql(
        "UPDATE work_tags SET status = 'applied' \
         WHERE work_id = ? AND node_id = ? AND status = 'suggested' AND source = 'inferred'",
        "UPDATE work_tags SET status = 'applied' \
         WHERE work_id = ?::uuid AND node_id = ? AND status = 'suggested' AND source = 'inferred'",
    );
    let affected = match db.backend() {
        Backend::Sqlite => sqlx::query(&sql)
            .bind(work_id)
            .bind(node_id)
            .execute(db.sqlite_pool().expect("sqlite"))
            .await?
            .rows_affected(),
        Backend::Postgres => sqlx::query(&sql)
            .bind(work_id)
            .bind(node_id)
            .execute(db.postgres_pool().expect("postgres"))
            .await?
            .rows_affected(),
    };
    Ok(affected > 0)
}

/// Reject a suggested tag.
pub async fn reject_tag(db: &Database, work_id: &str, node_id: &str) -> Result<bool> {
    let sql = db.sql(
        "UPDATE work_tags SET status = 'rejected' \
         WHERE work_id = ? AND node_id = ? AND status = 'suggested' AND source = 'inferred'",
        "UPDATE work_tags SET status = 'rejected' \
         WHERE work_id = ?::uuid AND node_id = ? AND status = 'suggested' AND source = 'inferred'",
    );
    let affected = match db.backend() {
        Backend::Sqlite => sqlx::query(&sql)
            .bind(work_id)
            .bind(node_id)
            .execute(db.sqlite_pool().expect("sqlite"))
            .await?
            .rows_affected(),
        Backend::Postgres => sqlx::query(&sql)
            .bind(work_id)
            .bind(node_id)
            .execute(db.postgres_pool().expect("postgres"))
            .await?
            .rows_affected(),
    };
    Ok(affected > 0)
}
