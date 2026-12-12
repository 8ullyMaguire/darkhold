//! Review-only entity extraction over stored unit text (M75-02).
//!
//! This module owns the chunk loop and the per-chunk abstention: a provider
//! that is down, refuses consent, or returns JSON that does not validate is
//! recorded as an abstention for that chunk and contributes **no** bundle.
//! The aggregation is the pure [`crate::ai_entities`] code, so the tests here
//! are about the orchestration, not about re-proving the tier mapping.
//!
//! It deliberately has no database handle. Writing a proposal is a separate
//! operation with its own review table and its own tests; a module that both
//! called a model and wrote authoritative tables would be the auto-apply the
//! owner forbade.

use darkhold_domain::ai::{AiAbstain, AiConsent, AiProvider, AiRequest, AiTask};
use darkhold_domain::ai_entities::{
    aggregate, chunk_with_overlap, AggregatedEntities, EntityBundle,
};

/// The prompt version recorded on every proposal this module produces.
///
/// A version is not decoration: when a later prompt changes what the model
/// sees, a reviewer must be able to tell which answer came from which prompt.
pub const PROMPT_VERSION: &str = "m75-02.v1";

/// The instruction sent with every chunk.
///
/// The schema is repeated here rather than left to the adapter so a provider
/// that is asked directly (a test, a different backend) receives the same
/// contract. The adapter may wrap it; it may not replace it with a looser one.
pub const EXTRACTION_INSTRUCTION: &str = r#"Return JSON only, with this exact shape:
{"tags":[{"name":"string","role":"primary|secondary|background","confidence":0.0}],
 "characters":[{"name":"string","prominence":"protagonist|supporting|cameo|mentioned","is_pov":true,"confidence":0.0}],
 "relationships":[{"a":"string","b":"string","rel_type":"romantic|platonic|familial|qpp|sexual|antagonistic|other","prominence":"primary|secondary|background","confidence":0.0}]}
Rules: use only the names and relationships in this chunk; do not guess an
ending or a whole-work pairing; confidence is 0..1; omit a field you cannot
support. Unknown fields are an error."#;

/// Chunk sizes for the first local-model pass.
///
/// 5,500 characters fits a 7B–8B model's usable context with room for the
/// instruction and the answer. 400 characters of overlap is enough to catch a
/// name introduced at a boundary without doubling the token bill.
pub const DEFAULT_MAX_CHARS: usize = 5_500;
/// See [`DEFAULT_MAX_CHARS`].
pub const DEFAULT_OVERLAP_CHARS: usize = 400;

/// The chunking parameters for one run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtractionConfig {
    /// Maximum characters per chunk.
    pub max_chars: usize,
    /// Characters repeated at the start of the next chunk.
    pub overlap_chars: usize,
}

impl Default for ExtractionConfig {
    fn default() -> Self {
        Self {
            max_chars: DEFAULT_MAX_CHARS,
            overlap_chars: DEFAULT_OVERLAP_CHARS,
        }
    }
}

/// What one run of a provider over a work's text produced.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExtractionReport {
    /// The number of chunks the work was split into.
    pub chunk_count: usize,
    /// The validated bundles, one per successful chunk.
    pub bundles: Vec<EntityBundle>,
    /// Why a chunk did not produce a bundle, in chunk order.
    pub abstentions: Vec<AiAbstain>,
    /// The aggregated proposals, empty when no bundle validated.
    pub aggregated: AggregatedEntities,
    /// The provider that answered, for the proposal row.
    pub model: String,
    /// The prompt version used, for the proposal row.
    pub prompt_version: String,
}

impl ExtractionReport {
    /// Whether this run produced anything a reviewer could look at.
    #[must_use]
    pub fn has_proposals(&self) -> bool {
        !self.aggregated.tags.is_empty()
            || !self.aggregated.characters.is_empty()
            || !self.aggregated.relationships.is_empty()
    }
}

/// Split `text`, ask the provider about each chunk, validate, and aggregate.
///
/// **Consent is checked before chunking.** A caller that has not been allowed
/// to send private text to this provider must not even build the request; the
/// early return also means an opt-out costs no tokens.
///
/// **A failed chunk does not abort the work.** One malformed answer is an
/// abstention for that chunk; the remaining chunks still run. If every chunk
/// abstains, the aggregated result is empty and the caller writes nothing.
pub async fn extract_work(
    provider: &dyn AiProvider,
    consent: &AiConsent,
    text: &str,
    config: ExtractionConfig,
) -> ExtractionReport {
    let mut report = ExtractionReport {
        model: provider.name().to_owned(),
        prompt_version: PROMPT_VERSION.to_owned(),
        ..ExtractionReport::default()
    };

    if let Err(abstain) = consent.permits(AiTask::MetadataSuggestions) {
        report.abstentions.push(abstain);
        return report;
    }
    if !provider.available(AiTask::MetadataSuggestions).await {
        report.abstentions.push(AiAbstain::NotConfigured);
        return report;
    }

    assert!(config.max_chars > 0, "chunk size must be positive");
    assert!(
        config.overlap_chars < config.max_chars,
        "overlap must be smaller than the chunk"
    );
    let chunks = chunk_with_overlap(text, config.max_chars, config.overlap_chars);
    report.chunk_count = chunks.len();

    for chunk in chunks {
        let request = AiRequest {
            task: AiTask::MetadataSuggestions,
            input: chunk,
            instruction: EXTRACTION_INSTRUCTION.to_owned(),
            dimensions: Vec::new(),
        };
        match provider.extract(&request).await {
            Ok(bundle) => match bundle.validate() {
                Ok(()) => report.bundles.push(bundle),
                Err(error) => report
                    .abstentions
                    .push(AiAbstain::InvalidOutput(error.to_string())),
            },
            Err(abstain) => report.abstentions.push(abstain),
        }
    }

    if !report.bundles.is_empty() {
        report.aggregated = aggregate(&report.bundles, report.chunk_count);
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use darkhold_domain::ai::{CostQuote, PreReadVerdict};
    use darkhold_domain::ai_entities::{
        CharacterSuggestion, RelationshipSuggestion, TagSuggestion,
    };
    use std::future::Future;
    use std::pin::Pin;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct MockProvider {
        available: bool,
        responses: Vec<darkhold_domain::ai::AiOutcome<EntityBundle>>,
        calls: AtomicUsize,
    }

    impl MockProvider {
        fn new(
            available: bool,
            responses: Vec<darkhold_domain::ai::AiOutcome<EntityBundle>>,
        ) -> Self {
            Self {
                available,
                responses,
                calls: AtomicUsize::new(0),
            }
        }
    }

    impl AiProvider for MockProvider {
        fn name(&self) -> &str {
            "mock"
        }

        fn available<'a>(
            &'a self,
            _task: AiTask,
        ) -> Pin<Box<dyn Future<Output = bool> + Send + 'a>> {
            Box::pin(async move { self.available })
        }

        fn quote<'a>(
            &'a self,
            _request: &'a AiRequest,
        ) -> Pin<Box<dyn Future<Output = darkhold_domain::ai::AiOutcome<CostQuote>> + Send + 'a>>
        {
            Box::pin(async { Ok(CostQuote::priced(0, "tokens")) })
        }

        fn run<'a>(
            &'a self,
            _request: &'a AiRequest,
        ) -> Pin<
            Box<
                dyn Future<Output = darkhold_domain::ai::AiOutcome<Vec<PreReadVerdict>>>
                    + Send
                    + 'a,
            >,
        > {
            Box::pin(async { Err(AiAbstain::NotConfigured) })
        }

        fn extract<'a>(
            &'a self,
            _request: &'a AiRequest,
        ) -> Pin<Box<dyn Future<Output = darkhold_domain::ai::AiOutcome<EntityBundle>> + Send + 'a>>
        {
            let index = self.calls.fetch_add(1, Ordering::SeqCst);
            let response = self
                .responses
                .get(index)
                .cloned()
                .unwrap_or(Err(AiAbstain::NotConfigured));
            Box::pin(async move { response })
        }

        fn charged<'a>(
            &'a self,
            _request: &'a AiRequest,
        ) -> Pin<Box<dyn Future<Output = darkhold_domain::ai::AiOutcome<CostQuote>> + Send + 'a>>
        {
            Box::pin(async { Ok(CostQuote::priced(0, "tokens")) })
        }
    }

    fn consent() -> AiConsent {
        AiConsent::private_text(true, true)
    }

    fn character(name: &str, tier: &str) -> CharacterSuggestion {
        CharacterSuggestion {
            name: name.to_owned(),
            prominence: tier.to_owned(),
            is_pov: false,
            confidence: 0.9,
        }
    }

    #[tokio::test]
    async fn malformed_output_is_an_abstention_and_writes_nothing() {
        let provider = MockProvider::new(
            true,
            vec![Err(AiAbstain::InvalidOutput("not json".to_owned()))],
        );
        let report = extract_work(
            &provider,
            &consent(),
            "A short chapter.",
            ExtractionConfig::default(),
        )
        .await;
        assert_eq!(report.chunk_count, 1);
        assert!(report.bundles.is_empty());
        assert!(matches!(
            report.abstentions.as_slice(),
            [AiAbstain::InvalidOutput(_)]
        ));
        assert!(!report.has_proposals());
    }

    #[tokio::test]
    async fn a_bundle_outside_the_vocabulary_abstains() {
        let provider = MockProvider::new(
            true,
            vec![Ok(EntityBundle {
                characters: vec![character("Harry", "main")],
                ..EntityBundle::default()
            })],
        );
        let report = extract_work(
            &provider,
            &consent(),
            "A short chapter.",
            ExtractionConfig::default(),
        )
        .await;
        assert!(report.bundles.is_empty());
        assert!(matches!(
            report.abstentions.as_slice(),
            [AiAbstain::InvalidOutput(_)]
        ));
    }

    #[tokio::test]
    async fn provider_outage_changes_nothing() {
        let provider = MockProvider::new(false, Vec::new());
        let report = extract_work(
            &provider,
            &consent(),
            "A short chapter.",
            ExtractionConfig::default(),
        )
        .await;
        assert_eq!(report.chunk_count, 0);
        assert!(report.bundles.is_empty());
        assert_eq!(report.abstentions, vec![AiAbstain::NotConfigured]);
        assert!(!report.has_proposals());
        assert_eq!(provider.calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn no_private_text_consent_makes_no_call() {
        let provider = MockProvider::new(
            true,
            vec![Ok(EntityBundle {
                characters: vec![character("Harry", "protagonist")],
                ..EntityBundle::default()
            })],
        );
        let report = extract_work(
            &provider,
            &AiConsent::private_text(true, false),
            "A short chapter.",
            ExtractionConfig::default(),
        )
        .await;
        assert_eq!(report.abstentions, vec![AiAbstain::NoConsent]);
        assert_eq!(provider.calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn two_chunks_one_character_collapse_to_one_proposal() {
        let bundle = EntityBundle {
            characters: vec![character("Harry's", "supporting")],
            ..EntityBundle::default()
        };
        let provider = MockProvider::new(true, vec![Ok(bundle.clone()), Ok(bundle)]);
        let text = "One sentence. ".repeat(700);
        let report = extract_work(
            &provider,
            &consent(),
            &text,
            ExtractionConfig {
                max_chars: 2_000,
                overlap_chars: 100,
            },
        )
        .await;
        assert!(report.chunk_count >= 2);
        assert_eq!(report.aggregated.characters.len(), 1);
        assert_eq!(report.aggregated.characters[0].support_chunks, 2);
    }

    #[tokio::test]
    async fn valid_tag_and_relationship_are_aggregated() {
        let bundle = EntityBundle {
            tags: vec![TagSuggestion {
                name: "Time Travel".to_owned(),
                role: "primary".to_owned(),
                confidence: 0.8,
            }],
            relationships: vec![RelationshipSuggestion {
                a: "Harry".to_owned(),
                b: "Ginny".to_owned(),
                rel_type: "romantic".to_owned(),
                prominence: "secondary".to_owned(),
                confidence: 0.8,
            }],
            ..EntityBundle::default()
        };
        let provider = MockProvider::new(true, vec![Ok(bundle.clone()), Ok(bundle)]);
        let report = extract_work(
            &provider,
            &consent(),
            &"A sentence. ".repeat(900),
            ExtractionConfig {
                max_chars: 2_000,
                overlap_chars: 100,
            },
        )
        .await;
        assert_eq!(report.aggregated.tags.len(), 1);
        assert_eq!(report.aggregated.relationships.len(), 1);
        assert_eq!(report.aggregated.relationships[0].support_chunks, 2);
    }
}
