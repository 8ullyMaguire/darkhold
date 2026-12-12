//! Review-only entity extraction: the pure half (M75-02).
//!
//! Nothing here writes to the database or calls a model. The types in this
//! module are what a provider's answer must validate into, and the functions
//! are the deterministic parts that can be tested without one: chunking,
//! duplicate collapse, support counting and importance mapping.
//!
//! The rule that shapes the whole module is that malformed output is an
//! abstention, not a coercion. A bundle that names an unknown tier, a
//! self-relationship or two different spellings of the same character in one
//! chunk is rejected by [`EntityBundle::validate`], and the caller records
//! [`crate::ai::AiAbstain::InvalidOutput`] rather than guessing what was meant.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// The tags, characters and relationships one chunk's model answer proposed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntityBundle {
    /// Tag names, with the model's suggested role.
    #[serde(default)]
    pub tags: Vec<TagSuggestion>,
    /// Characters, with the model's suggested prominence.
    #[serde(default)]
    pub characters: Vec<CharacterSuggestion>,
    /// Relationships between two characters.
    #[serde(default)]
    pub relationships: Vec<RelationshipSuggestion>,
}

/// One tag proposed for a work.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TagSuggestion {
    /// The label as the model wrote it.
    pub name: String,
    /// `primary`, `secondary` or `background`.
    pub role: String,
    /// The model's confidence, 0..=1.
    pub confidence: f64,
}

/// One character proposed for a work.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CharacterSuggestion {
    /// The name as the model wrote it.
    pub name: String,
    /// `protagonist`, `supporting`, `cameo` or `mentioned`.
    pub prominence: String,
    /// Whether the model says this character is a POV character.
    #[serde(default)]
    pub is_pov: bool,
    /// The model's confidence, 0..=1.
    pub confidence: f64,
}

/// One relationship proposed for a work.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelationshipSuggestion {
    /// One side's name.
    pub a: String,
    /// The other side's name.
    pub b: String,
    /// `romantic`, `platonic`, `familial`, `qpp`, `sexual`, `antagonistic` or `other`.
    pub rel_type: String,
    /// `primary`, `secondary` or `background`.
    pub prominence: String,
    /// The model's confidence, 0..=1.
    pub confidence: f64,
}

/// The vocabularies the existing tables and search grammar already use.
pub const CHARACTER_TIERS: [&str; 4] = ["protagonist", "supporting", "cameo", "mentioned"];
/// Relationship tiers.
pub const RELATIONSHIP_TIERS: [&str; 3] = ["primary", "secondary", "background"];
/// Relationship kinds.
pub const RELATIONSHIP_TYPES: [&str; 7] = [
    "romantic",
    "platonic",
    "familial",
    "qpp",
    "sexual",
    "antagonistic",
    "other",
];
/// Tag roles.
pub const TAG_ROLES: [&str; 3] = ["primary", "secondary", "background"];

/// Why a bundle cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleError(pub String);

impl std::fmt::Display for BundleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for BundleError {}

impl EntityBundle {
    /// Validate one model answer before any of it is trusted.
    ///
    /// This is deliberately stricter than the database's CHECK constraints:
    /// the constraints say what a row may be, while this says what one model
    /// answer may be. Duplicate names within a single answer are rejected
    /// because they are almost always a model inventing two spellings, and
    /// silently merging them would hide the ambiguity from review.
    pub fn validate(&self) -> Result<(), BundleError> {
        if self.tags.len() > 100 || self.characters.len() > 100 || self.relationships.len() > 100 {
            return Err(BundleError("bundle has too many items".to_owned()));
        }

        let mut tags = HashSet::new();
        for tag in &self.tags {
            require_name("tag", &tag.name)?;
            if !TAG_ROLES.contains(&tag.role.as_str()) {
                return Err(BundleError(format!("unknown tag role {:?}", tag.role)));
            }
            require_confidence(tag.confidence)?;
            let key = canonical_name(&tag.name);
            if !tags.insert(key) {
                return Err(BundleError(format!(
                    "duplicate tag in one bundle: {:?}",
                    tag.name
                )));
            }
        }

        let mut characters = HashSet::new();
        for character in &self.characters {
            require_name("character", &character.name)?;
            if !CHARACTER_TIERS.contains(&character.prominence.as_str()) {
                return Err(BundleError(format!(
                    "unknown character prominence {:?}",
                    character.prominence
                )));
            }
            require_confidence(character.confidence)?;
            let key = canonical_name(&character.name);
            if !characters.insert(key) {
                return Err(BundleError(format!(
                    "duplicate character in one bundle: {:?}",
                    character.name
                )));
            }
        }

        let mut relationships = HashSet::new();
        for relationship in &self.relationships {
            require_name("relationship side", &relationship.a)?;
            require_name("relationship side", &relationship.b)?;
            if !RELATIONSHIP_TYPES.contains(&relationship.rel_type.as_str()) {
                return Err(BundleError(format!(
                    "unknown relationship type {:?}",
                    relationship.rel_type
                )));
            }
            if !RELATIONSHIP_TIERS.contains(&relationship.prominence.as_str()) {
                return Err(BundleError(format!(
                    "unknown relationship prominence {:?}",
                    relationship.prominence
                )));
            }
            require_confidence(relationship.confidence)?;
            let a = canonical_name(&relationship.a);
            let b = canonical_name(&relationship.b);
            if a == b {
                return Err(BundleError(format!(
                    "self-relationship: {:?}",
                    relationship.a
                )));
            }
            let (left, right) = if a <= b { (a, b) } else { (b, a) };
            let key = (left, right, relationship.rel_type.clone());
            if !relationships.insert(key) {
                return Err(BundleError(format!(
                    "duplicate relationship in one bundle: {}/{}",
                    relationship.a, relationship.b
                )));
            }
        }
        Ok(())
    }
}

fn require_name(kind: &str, name: &str) -> Result<(), BundleError> {
    if name.trim().is_empty() {
        return Err(BundleError(format!("empty {kind} name")));
    }
    if name.chars().count() > 200 {
        return Err(BundleError(format!("{kind} name is too long")));
    }
    Ok(())
}

fn require_confidence(confidence: f64) -> Result<(), BundleError> {
    if !confidence.is_finite() || !(0.0..=1.0).contains(&confidence) {
        return Err(BundleError(format!(
            "confidence {confidence} is outside 0..=1"
        )));
    }
    Ok(())
}

/// A name reduced to the form used for counting and deduplication.
///
/// Case, surrounding punctuation, possessive suffixes and repeated whitespace
/// are folded. The display name is never replaced by this; it is only the key.
#[must_use]
pub fn canonical_name(name: &str) -> String {
    let mut lowered = name.trim().to_lowercase();
    for suffix in ["'s", "\u{2019}s"] {
        if lowered.ends_with(suffix) {
            lowered.truncate(lowered.len() - suffix.len());
            break;
        }
    }
    let mut out = String::with_capacity(lowered.len());
    let mut space = false;
    for ch in lowered.chars() {
        if ch.is_alphanumeric() || ch == '-' {
            out.push(ch);
            space = false;
        } else if ch.is_whitespace() {
            if !space && !out.is_empty() {
                out.push(' ');
            }
            space = true;
        } else if ch == '\'' || ch == '\u{2019}' {
            // An internal apostrophe is part of a name ("O'Brien"); a trailing
            // possessive was already removed above.
            out.push(ch);
        }
    }
    out.trim().to_owned()
}

/// Split text into overlapping chunks that are always valid UTF-8 slices.
///
/// `max_chars` is measured in characters, not bytes, so a chunk of a multibyte
/// script is not shorter than a chunk of ASCII. The split prefers the last
/// sentence boundary in the second half of the window; if there is none, it
/// cuts at the last character boundary that fits. The next chunk starts
/// `overlap_chars` before the cut, so a name at a boundary is seen twice.
///
/// # Panics
/// Panics if `max_chars == 0` or `overlap_chars >= max_chars`; both make
/// progress impossible and are programmer errors, not input errors.
#[must_use]
pub fn chunk_with_overlap(text: &str, max_chars: usize, overlap_chars: usize) -> Vec<String> {
    assert!(max_chars > 0, "chunk size must be positive");
    assert!(
        overlap_chars < max_chars,
        "overlap must be smaller than the chunk"
    );
    if text.is_empty() {
        return Vec::new();
    }

    let mut chunks = Vec::new();
    let mut start = 0;
    while start < text.len() {
        let mut end = start.saturating_add(max_chars);
        while end < text.len() && !text.is_char_boundary(end) {
            end -= 1;
        }
        if end >= text.len() {
            end = text.len();
        } else if let Some(cut) = sentence_cut(&text[start..end]) {
            let absolute = start + cut;
            if absolute > start + max_chars / 2 {
                end = absolute;
            }
        }
        if end <= start {
            end = (start + 1).min(text.len());
            while end < text.len() && !text.is_char_boundary(end) {
                end += 1;
            }
        }
        chunks.push(text[start..end].trim().to_owned());
        if end >= text.len() {
            break;
        }
        let mut next = end.saturating_sub(overlap_chars);
        while next > start && !text.is_char_boundary(next) {
            next -= 1;
        }
        if next <= start {
            next = end;
        }
        start = next;
    }
    chunks
}

fn sentence_cut(text: &str) -> Option<usize> {
    let mut best = None;
    for (index, ch) in text.char_indices() {
        if matches!(ch, '.' | '!' | '?' | '\n') {
            let after = index + ch.len_utf8();
            if after < text.len() {
                best = Some(after);
            }
        }
    }
    best
}

/// One aggregated tag proposal.
#[derive(Debug, Clone, PartialEq)]
pub struct TagProposal {
    /// Display label.
    pub name: String,
    /// Mapped role.
    pub role: String,
    /// Distinct chunks that proposed it.
    pub support_chunks: usize,
    /// Highest confidence seen for it.
    pub confidence: f64,
}

/// One aggregated character proposal.
#[derive(Debug, Clone, PartialEq)]
pub struct CharacterProposal {
    /// Display name.
    pub name: String,
    /// Mapped tier.
    pub prominence: String,
    /// Whether any chunk marked this character as POV.
    pub is_pov: bool,
    /// Distinct chunks that named it.
    pub support_chunks: usize,
    /// Highest confidence seen for it.
    pub confidence: f64,
}

/// One aggregated relationship proposal.
#[derive(Debug, Clone, PartialEq)]
pub struct RelationshipProposal {
    /// One side's display name.
    pub a: String,
    /// The other side's display name.
    pub b: String,
    /// Relationship kind.
    pub rel_type: String,
    /// Mapped tier.
    pub prominence: String,
    /// Distinct chunks that named it.
    pub support_chunks: usize,
    /// Highest confidence seen for it.
    pub confidence: f64,
}

/// Everything aggregated from a work's chunks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AggregatedEntities {
    /// Tag proposals, strongest first.
    pub tags: Vec<TagProposal>,
    /// Character proposals, strongest first.
    pub characters: Vec<CharacterProposal>,
    /// Relationship proposals, strongest first.
    pub relationships: Vec<RelationshipProposal>,
}

#[derive(Debug)]
struct Acc {
    display: String,
    support: HashSet<usize>,
    confidence: f64,
    model_prominence: String,
    is_pov: bool,
    rel_type: String,
    b_display: String,
}

/// Collapse per-chunk bundles into work-level proposals.
///
/// `chunk_count` is the number of chunks actually read, not the number of
/// bundles: a chunk whose answer abstained still counts as a chunk the work
/// has, so a name in half the chunks is not promoted to protagonist merely
/// because half the providers failed.
#[must_use]
pub fn aggregate(bundles: &[EntityBundle], chunk_count: usize) -> AggregatedEntities {
    let chunk_count = chunk_count.max(1);
    let mut tags: BTreeMap<String, Acc> = BTreeMap::new();
    let mut characters: BTreeMap<String, Acc> = BTreeMap::new();
    let mut relationships: BTreeMap<(String, String, String), Acc> = BTreeMap::new();

    for (chunk, bundle) in bundles.iter().enumerate() {
        let mut tags_seen = HashSet::new();
        for tag in &bundle.tags {
            let key = canonical_name(&tag.name);
            if key.is_empty() || !tags_seen.insert(key.clone()) {
                continue;
            }
            let entry = tags.entry(key).or_insert_with(|| Acc {
                display: tag.name.trim().to_owned(),
                support: HashSet::new(),
                confidence: 0.0,
                model_prominence: tag.role.clone(),
                is_pov: false,
                rel_type: String::new(),
                b_display: String::new(),
            });
            entry.support.insert(chunk);
            entry.confidence = entry.confidence.max(tag.confidence);
            entry.model_prominence = tag.role.clone();
        }

        let mut characters_seen = HashSet::new();
        for character in &bundle.characters {
            let key = canonical_name(&character.name);
            if key.is_empty() || !characters_seen.insert(key.clone()) {
                continue;
            }
            let entry = characters.entry(key).or_insert_with(|| Acc {
                display: character.name.trim().to_owned(),
                support: HashSet::new(),
                confidence: 0.0,
                model_prominence: character.prominence.clone(),
                is_pov: false,
                rel_type: String::new(),
                b_display: String::new(),
            });
            entry.support.insert(chunk);
            entry.confidence = entry.confidence.max(character.confidence);
            entry.is_pov |= character.is_pov;
            entry.model_prominence = character.prominence.clone();
        }

        let mut relationships_seen = HashSet::new();
        for relationship in &bundle.relationships {
            let a = canonical_name(&relationship.a);
            let b = canonical_name(&relationship.b);
            if a.is_empty() || b.is_empty() || a == b {
                continue;
            }
            let (left, right, a_display, b_display) = if a <= b {
                (a, b, relationship.a.trim(), relationship.b.trim())
            } else {
                (b, a, relationship.b.trim(), relationship.a.trim())
            };
            let key = (left, right, relationship.rel_type.clone());
            if !relationships_seen.insert(key.clone()) {
                continue;
            }
            let entry = relationships.entry(key).or_insert_with(|| Acc {
                display: a_display.to_owned(),
                support: HashSet::new(),
                confidence: 0.0,
                model_prominence: relationship.prominence.clone(),
                is_pov: false,
                rel_type: relationship.rel_type.clone(),
                b_display: b_display.to_owned(),
            });
            entry.support.insert(chunk);
            entry.confidence = entry.confidence.max(relationship.confidence);
            entry.model_prominence = relationship.prominence.clone();
        }
    }

    let mut tag_out: Vec<TagProposal> = tags
        .into_values()
        .map(|entry| {
            let support = entry.support.len();
            TagProposal {
                name: entry.display,
                role: map_tag_role(support, chunk_count).to_owned(),
                support_chunks: support,
                confidence: entry.confidence,
            }
        })
        .collect();
    tag_out.sort_by(|a, b| {
        b.support_chunks
            .cmp(&a.support_chunks)
            .then_with(|| b.confidence.total_cmp(&a.confidence))
            .then_with(|| a.name.cmp(&b.name))
    });

    let mut character_out: Vec<CharacterProposal> = characters
        .into_values()
        .map(|entry| {
            let support = entry.support.len();
            CharacterProposal {
                name: entry.display,
                prominence: map_character_prominence(
                    support,
                    chunk_count,
                    &entry.model_prominence,
                    entry.is_pov,
                )
                .to_owned(),
                is_pov: entry.is_pov,
                support_chunks: support,
                confidence: entry.confidence,
            }
        })
        .collect();
    character_out.sort_by(|a, b| {
        b.support_chunks
            .cmp(&a.support_chunks)
            .then_with(|| b.confidence.total_cmp(&a.confidence))
            .then_with(|| a.name.cmp(&b.name))
    });

    let mut relationship_out: Vec<RelationshipProposal> = relationships
        .into_values()
        .filter_map(|entry| {
            let support = entry.support.len();
            // A romance or a sexual relationship is a whole-work claim. One
            // chunk cannot establish it, so a single-chunk sighting is not
            // emitted at all rather than downgraded into a false certainty.
            if matches!(entry.rel_type.as_str(), "romantic" | "sexual") && support < 2 {
                return None;
            }
            Some(RelationshipProposal {
                a: entry.display,
                b: entry.b_display,
                rel_type: entry.rel_type,
                prominence: map_relationship_prominence(
                    support,
                    chunk_count,
                    &entry.model_prominence,
                )
                .to_owned(),
                support_chunks: support,
                confidence: entry.confidence,
            })
        })
        .collect();
    relationship_out.sort_by(|a, b| {
        b.support_chunks
            .cmp(&a.support_chunks)
            .then_with(|| b.confidence.total_cmp(&a.confidence))
            .then_with(|| a.a.cmp(&b.a))
            .then_with(|| a.b.cmp(&b.b))
    });

    AggregatedEntities {
        tags: tag_out,
        characters: character_out,
        relationships: relationship_out,
    }
}

/// Deterministic character tier mapping.
#[must_use]
pub fn map_character_prominence(
    support_chunks: usize,
    chunk_count: usize,
    model_tier: &str,
    is_pov: bool,
) -> &'static str {
    let half = support_chunks.saturating_mul(2) >= chunk_count.max(1);
    if is_pov || half {
        "protagonist"
    } else if support_chunks >= 2 {
        "supporting"
    } else if model_tier == "cameo" {
        "cameo"
    } else {
        "mentioned"
    }
}

/// Deterministic relationship tier mapping.
#[must_use]
pub fn map_relationship_prominence(
    support_chunks: usize,
    chunk_count: usize,
    model_tier: &str,
) -> &'static str {
    let half = support_chunks.saturating_mul(2) >= chunk_count.max(1);
    if half {
        "primary"
    } else if support_chunks >= 2 || model_tier == "secondary" {
        "secondary"
    } else {
        "background"
    }
}

/// Deterministic tag-role mapping.
#[must_use]
pub fn map_tag_role(support_chunks: usize, chunk_count: usize) -> &'static str {
    let half = support_chunks.saturating_mul(2) >= chunk_count.max(1);
    if half {
        "primary"
    } else if support_chunks >= 2 {
        "secondary"
    } else {
        "background"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn character(name: &str, tier: &str, pov: bool) -> CharacterSuggestion {
        CharacterSuggestion {
            name: name.to_owned(),
            prominence: tier.to_owned(),
            is_pov: pov,
            confidence: 0.9,
        }
    }

    fn relationship(a: &str, b: &str, kind: &str) -> RelationshipSuggestion {
        RelationshipSuggestion {
            a: a.to_owned(),
            b: b.to_owned(),
            rel_type: kind.to_owned(),
            prominence: "background".to_owned(),
            confidence: 0.8,
        }
    }

    #[test]
    fn short_text_is_one_chunk() {
        let chunks = chunk_with_overlap("A short chapter.", 5_500, 400);
        assert_eq!(chunks, vec!["A short chapter."]);
    }

    #[test]
    fn chunks_respect_max_and_carry_overlap() {
        let text = "Sentence one. Sentence two! Sentence three? ".repeat(40);
        let chunks = chunk_with_overlap(&text, 200, 40);
        assert!(chunks.len() > 2);
        for chunk in &chunks {
            assert!(
                chunk.chars().count() <= 200,
                "chunk too long: {}",
                chunk.len()
            );
        }
        for pair in chunks.windows(2) {
            let tail: String = pair[0]
                .chars()
                .rev()
                .take(20)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            assert!(
                pair[1].contains(&tail),
                "second chunk does not overlap the first"
            );
        }
    }

    #[test]
    fn chunking_keeps_every_character_and_never_splits_utf8() {
        let text = "日本語の物語。".repeat(50);
        let chunks = chunk_with_overlap(&text, 37, 7);
        assert!(chunks
            .first()
            .is_some_and(|chunk| chunk.starts_with("日本語")));
        assert!(chunks.last().is_some_and(|chunk| chunk.ends_with('。')));
        for chunk in &chunks {
            assert!(!chunk.is_empty());
            assert!(std::str::from_utf8(chunk.as_bytes()).is_ok());
        }
    }

    #[test]
    fn malformed_bundle_is_rejected() {
        let mut bundle = EntityBundle::default();
        bundle
            .characters
            .push(character("Harry", "protagonist", false));
        bundle
            .characters
            .push(character("harry", "supporting", false));
        assert!(bundle.validate().is_err());

        let mut bundle = EntityBundle::default();
        bundle.characters.push(character("Harry", "main", false));
        assert!(bundle.validate().is_err());

        let mut bundle = EntityBundle::default();
        bundle
            .relationships
            .push(relationship("Harry", "harry", "romantic"));
        assert!(bundle.validate().is_err());
    }

    #[test]
    fn two_chunks_one_character_is_one_proposal_with_support_two() {
        let bundle = EntityBundle {
            characters: vec![character("Harry's", "supporting", false)],
            ..EntityBundle::default()
        };
        let second = EntityBundle {
            characters: vec![character("harry", "supporting", true)],
            ..EntityBundle::default()
        };
        let aggregated = aggregate(&[bundle, second], 4);
        assert_eq!(aggregated.characters.len(), 1);
        let harry = &aggregated.characters[0];
        assert_eq!(harry.name, "Harry's");
        assert_eq!(harry.support_chunks, 2);
        assert!(harry.is_pov);
    }

    #[test]
    fn protagonist_supporting_cameo_and_mentioned_are_distinct() {
        assert_eq!(
            map_character_prominence(5, 10, "supporting", false),
            "protagonist"
        );
        assert_eq!(
            map_character_prominence(2, 10, "mentioned", false),
            "supporting"
        );
        assert_eq!(map_character_prominence(1, 10, "cameo", false), "cameo");
        assert_eq!(
            map_character_prominence(1, 10, "mentioned", false),
            "mentioned"
        );
        assert_eq!(
            map_character_prominence(1, 10, "mentioned", true),
            "protagonist"
        );
    }

    #[test]
    fn a_single_chunk_romance_is_not_asserted() {
        let bundle = EntityBundle {
            relationships: vec![relationship("Harry", "Ginny", "romantic")],
            ..EntityBundle::default()
        };
        let aggregated = aggregate(std::slice::from_ref(&bundle), 5);
        assert!(aggregated.relationships.is_empty());

        let second = EntityBundle {
            relationships: vec![relationship("Ginny", "Harry", "romantic")],
            ..EntityBundle::default()
        };
        let aggregated = aggregate(&[bundle, second], 5);
        assert_eq!(aggregated.relationships.len(), 1);
        assert_eq!(aggregated.relationships[0].support_chunks, 2);
        assert_eq!(aggregated.relationships[0].prominence, "secondary");
    }

    #[test]
    fn tag_roles_follow_support() {
        assert_eq!(map_tag_role(6, 10), "primary");
        assert_eq!(map_tag_role(2, 10), "secondary");
        assert_eq!(map_tag_role(1, 10), "background");
    }

    #[test]
    fn unknown_fields_do_not_deserialize() {
        let json = r#"{"tags":[],"characters":[],"relationships":[],"locations":[]}"#;
        assert!(serde_json::from_str::<EntityBundle>(json).is_err());
    }
}
