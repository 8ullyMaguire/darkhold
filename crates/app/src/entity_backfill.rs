//! One work's review-only extraction run, from stored text to suggestions.
//!
//! The pipeline is deliberately split: [`extract_work`](crate::entity_extract::extract_work)
//! sees text and a provider and returns aggregates, while this module is the
//! only place that writes those aggregates into the two review shapes. It never
//! calls `accept_entity_proposal`, `accept_tag`, or any authoritative table.
//!
//! A run with no proposals writes nothing. A run that fails halfway may have
//! already written some suggestions; suggestions are inert, so retrying is
//! safe and `insert_suggestions` is `ON CONFLICT DO NOTHING`.

use darkhold_db::entity_proposals::{self, ProposalInput};
use darkhold_db::{taxonomy, Database};
use darkhold_domain::ai::{AiConsent, AiProvider};

use crate::entity_extract::{extract_work, ExtractionConfig, ExtractionReport};

/// Read the work's current text, ask the provider, and write only suggestions.
///
/// Returns the report even when every chunk abstained: the caller needs to see
/// why nothing was written. Tags land in `work_tags` as
/// `source='inferred', status='suggested'`; characters and relationships land
/// in `ai_entity_proposals`. Neither table is authoritative.
pub async fn suggest_work(
    db: &Database,
    provider: &dyn AiProvider,
    consent: &AiConsent,
    work_id: &str,
    config: ExtractionConfig,
) -> anyhow::Result<ExtractionReport> {
    let text = entity_proposals::work_text(db, work_id).await?;
    if text.trim().is_empty() {
        anyhow::bail!("work {work_id} has no stored text to extract from");
    }

    let report = extract_work(provider, consent, &text, config).await;
    if !report.has_proposals() {
        return Ok(report);
    }

    for tag in &report.aggregated.tags {
        let node = taxonomy::ensure_node_from_signal(db, "tag", &tag.name).await?;
        entity_proposals::suggest_tag(
            db,
            work_id,
            &node.id,
            &tag.role,
            tag.confidence,
            i64::try_from(tag.support_chunks).unwrap_or(i64::MAX),
        )
        .await?;
    }

    let mut proposals = Vec::new();
    for character in &report.aggregated.characters {
        proposals.push(ProposalInput {
            work_id: work_id.to_owned(),
            kind: "character".to_owned(),
            subject_name: character.name.clone(),
            object_name: None,
            rel_type: None,
            prominence: character.prominence.clone(),
            is_pov: character.is_pov,
            confidence: character.confidence,
            support_chunks: i64::try_from(character.support_chunks).unwrap_or(i64::MAX),
            evidence_json: serde_json::json!({
                "support_chunks": character.support_chunks,
                "confidence": character.confidence,
            })
            .to_string(),
            model: report.model.clone(),
            prompt_version: report.prompt_version.clone(),
        });
    }
    for relationship in &report.aggregated.relationships {
        proposals.push(ProposalInput {
            work_id: work_id.to_owned(),
            kind: "relationship".to_owned(),
            subject_name: relationship.a.clone(),
            object_name: Some(relationship.b.clone()),
            rel_type: Some(relationship.rel_type.clone()),
            prominence: relationship.prominence.clone(),
            is_pov: false,
            confidence: relationship.confidence,
            support_chunks: i64::try_from(relationship.support_chunks).unwrap_or(i64::MAX),
            evidence_json: serde_json::json!({
                "support_chunks": relationship.support_chunks,
                "confidence": relationship.confidence,
            })
            .to_string(),
            model: report.model.clone(),
            prompt_version: report.prompt_version.clone(),
        });
    }
    entity_proposals::insert_suggestions(db, &proposals).await?;

    Ok(report)
}

/// The instruction an extraction provider receives.
pub fn extraction_instruction() -> &'static str {
    crate::entity_extract::EXTRACTION_INSTRUCTION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instruction_names_the_schema_and_forbids_locations() {
        let instruction = extraction_instruction();
        assert!(instruction.contains("tags"));
        assert!(instruction.contains("characters"));
        assert!(instruction.contains("relationships"));
        assert!(instruction.to_lowercase().contains("location"));
    }
}
