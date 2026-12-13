//! The human review door for M75-02 entity extraction.
//!
//! The model writes `ai_entity_proposals` and `work_tags(status='suggested')`.
//! Nothing it writes reaches `work_characters`, `work_relationships` or an
//! `applied` tag until one of these routes is called. Every route is the
//! work owner's: a cast claim or a tag is a claim about the work, and an
//! operator who could accept model output into an author's work would be
//! putting words in the author's mouth.
//!
//! There is deliberately no "accept everything" with an empty body. A bulk
//! accept must name its ids; a reviewer who has not looked at a proposal cannot
//! accidentally approve it by pressing the wrong button.

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use darkhold_domain::ai::AiConsent;
use darkhold_domain::AppError;

use crate::ai::http::AiHttp;
use crate::ai::OpenAiCompatible;
use crate::auth::RequireSession;
use crate::entity_backfill;
use crate::entity_extract::ExtractionConfig;
use crate::http::{ApiError, ApiResult};
use crate::state::AppState;

/// Mount the review routes.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/works/{id}/suggestions", get(list))
        .route("/works/{id}/suggestions/extract", post(extract))
        .route(
            "/works/{id}/suggestions/{proposal_id}/accept",
            post(accept_one),
        )
        .route(
            "/works/{id}/suggestions/{proposal_id}/reject",
            post(reject_one),
        )
        .route(
            "/works/{id}/suggestions/tags/{node}/accept",
            post(accept_tag),
        )
        .route(
            "/works/{id}/suggestions/tags/{node}/reject",
            post(reject_tag),
        )
        .route("/works/{id}/suggestions/accept", post(accept_many))
}

async fn require_owner(state: &AppState, work_id: &str, account: &str) -> ApiResult<()> {
    let owned = darkhold_db::orphan::owned_by(state.db(), work_id, account)
        .await
        .map_err(|error| ApiError(AppError::Internal(error)))?;
    if !owned {
        return Err(ApiError(AppError::NotFound { resource: "work" }));
    }
    Ok(())
}

fn proposal_json(proposal: &darkhold_db::entity_proposals::EntityProposal) -> Value {
    json!({
        "id": &proposal.id,
        "kind": &proposal.kind,
        "subject_name": &proposal.subject_name,
        "object_name": &proposal.object_name,
        "rel_type": &proposal.rel_type,
        "prominence": &proposal.prominence,
        "is_pov": proposal.is_pov != 0,
        "confidence": proposal.confidence,
        "support_chunks": proposal.support_chunks,
        "model": &proposal.model,
        "prompt_version": &proposal.prompt_version,
        "state": &proposal.state,
        "created_at": &proposal.created_at,
    })
}

/// Run extraction once and write suggestions, but never accept them.
///
/// Disabled without configuration: `DARKHOLD_AI_BASE_URL` and
/// `DARKHOLD_AI_MODEL` must both be set, and
/// `DARKHOLD_AI_PRIVATE_TEXT_CONSENT=1` is the operator's explicit §23.7
/// consent. The provider is constructed with private text allowed only after
/// that check, and the run writes nothing authoritative.
async fn extract(
    State(state): State<AppState>,
    session: RequireSession,
    Path(work_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let account = session.0.account_id.to_string();
    require_owner(&state, &work_id, &account).await?;

    let base = std::env::var("DARKHOLD_AI_BASE_URL")
        .ok()
        .filter(|value| !value.trim().is_empty());
    let model = std::env::var("DARKHOLD_AI_MODEL")
        .ok()
        .filter(|value| !value.trim().is_empty());
    let (Some(base), Some(model)) = (base, model) else {
        return Err(ApiError(AppError::SourceUnavailable {
            domain: "local AI extraction is not configured".to_owned(),
        }));
    };
    let consented = std::env::var("DARKHOLD_AI_PRIVATE_TEXT_CONSENT")
        .map(|value| value == "1" || value.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if !consented {
        return Err(ApiError(AppError::SourceUnavailable {
            domain: "local AI extraction has no private-text consent".to_owned(),
        }));
    }

    let http = AiHttp::new(&base).allow_private_text(true);
    let provider = OpenAiCompatible::with_http(http, &model, "operator-configured local provider");
    let report = entity_backfill::suggest_work(
        state.db(),
        &provider,
        &AiConsent::private_text(true, true),
        &work_id,
        ExtractionConfig::default(),
    )
    .await
    .map_err(|error| ApiError(AppError::Internal(error)))?;

    Ok(Json(json!({
        "work_id": work_id,
        "chunks": report.chunk_count,
        "abstentions": report.abstentions.len(),
        "tags": report.aggregated.tags.len(),
        "characters": report.aggregated.characters.len(),
        "relationships": report.aggregated.relationships.len(),
        "model": report.model,
        "prompt_version": report.prompt_version,
    })))
}

/// List the work's pending proposals and suggested tags.
async fn list(
    State(state): State<AppState>,
    session: RequireSession,
    Path(work_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let account = session.0.account_id.to_string();
    require_owner(&state, &work_id, &account).await?;
    let proposals =
        darkhold_db::entity_proposals::list_for_work(state.db(), &work_id, Some("suggested"))
            .await
            .map_err(|error| ApiError(AppError::Internal(error)))?;
    let tags = darkhold_db::entity_proposals::list_suggested_tags(state.db(), &work_id)
        .await
        .map_err(|error| ApiError(AppError::Internal(error)))?;
    Ok(Json(json!({
        "proposals": proposals.iter().map(proposal_json).collect::<Vec<_>>(),
        "tags": tags.iter().map(|tag| json!({
            "node_id": &tag.node_id,
            "name": &tag.name,
            "role": &tag.role,
            "prominence": tag.prominence,
            "confidence": tag.confidence,
            "added_at": &tag.added_at,
        })).collect::<Vec<_>>(),
    })))
}

async fn owner_and_proposal(
    state: &AppState,
    session: &RequireSession,
    work_id: &str,
    proposal_id: &str,
) -> ApiResult<darkhold_db::entity_proposals::EntityProposal> {
    let account = session.0.account_id.to_string();
    require_owner(state, work_id, &account).await?;
    let proposal = darkhold_db::entity_proposals::get(state.db(), proposal_id)
        .await
        .map_err(|error| ApiError(AppError::Internal(error)))?
        .ok_or_else(|| {
            ApiError(AppError::NotFound {
                resource: "proposal",
            })
        })?;
    if proposal.work_id != work_id {
        return Err(ApiError(AppError::NotFound {
            resource: "proposal",
        }));
    }
    Ok(proposal)
}

/// Accept one proposal.
async fn accept_one(
    State(state): State<AppState>,
    session: RequireSession,
    Path((work_id, proposal_id)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    owner_and_proposal(&state, &session, &work_id, &proposal_id).await?;
    let account = session.0.account_id.to_string();
    let proposal =
        darkhold_db::entity_proposals::accept_entity_proposal(state.db(), &proposal_id, &account)
            .await
            .map_err(|error| ApiError(AppError::Internal(error)))?;
    Ok(Json(json!({ "proposal": proposal_json(&proposal) })))
}

/// Reject one proposal.
async fn reject_one(
    State(state): State<AppState>,
    session: RequireSession,
    Path((work_id, proposal_id)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    owner_and_proposal(&state, &session, &work_id, &proposal_id).await?;
    let account = session.0.account_id.to_string();
    let proposal =
        darkhold_db::entity_proposals::reject_entity_proposal(state.db(), &proposal_id, &account)
            .await
            .map_err(|error| ApiError(AppError::Internal(error)))?;
    Ok(Json(json!({ "proposal": proposal_json(&proposal) })))
}

#[derive(Debug, Deserialize)]
struct BulkBody {
    ids: Vec<String>,
}

/// Accept named proposals. An empty list is a refusal, not "all".
async fn accept_many(
    State(state): State<AppState>,
    session: RequireSession,
    Path(work_id): Path<String>,
    Json(body): Json<BulkBody>,
) -> ApiResult<Json<Value>> {
    let account = session.0.account_id.to_string();
    require_owner(&state, &work_id, &account).await?;
    if body.ids.is_empty() {
        return Err(ApiError(AppError::field(
            "ids",
            "name at least one proposal; there is no accept-all",
        )));
    }
    let mut accepted = Vec::new();
    for id in &body.ids {
        let proposal = owner_and_proposal(&state, &session, &work_id, id).await?;
        if proposal.state != "suggested" {
            return Err(ApiError(AppError::field(
                "ids",
                "every id must name a suggested proposal",
            )));
        }
        let stored =
            darkhold_db::entity_proposals::accept_entity_proposal(state.db(), id, &account)
                .await
                .map_err(|error| ApiError(AppError::Internal(error)))?;
        accepted.push(proposal_json(&stored));
    }
    Ok(Json(json!({ "accepted": accepted })))
}

/// Accept a suggested tag.
async fn accept_tag(
    State(state): State<AppState>,
    session: RequireSession,
    Path((work_id, node)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    let account = session.0.account_id.to_string();
    require_owner(&state, &work_id, &account).await?;
    let changed = darkhold_db::entity_proposals::accept_tag(state.db(), &work_id, &node)
        .await
        .map_err(|error| ApiError(AppError::Internal(error)))?;
    if !changed {
        return Err(ApiError(AppError::NotFound {
            resource: "tag suggestion",
        }));
    }
    Ok(Json(json!({ "accepted": true, "node_id": node })))
}

/// Reject a suggested tag.
async fn reject_tag(
    State(state): State<AppState>,
    session: RequireSession,
    Path((work_id, node)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    let account = session.0.account_id.to_string();
    require_owner(&state, &work_id, &account).await?;
    let changed = darkhold_db::entity_proposals::reject_tag(state.db(), &work_id, &node)
        .await
        .map_err(|error| ApiError(AppError::Internal(error)))?;
    if !changed {
        return Err(ApiError(AppError::NotFound {
            resource: "tag suggestion",
        }));
    }
    Ok(Json(json!({ "rejected": true, "node_id": node })))
}
