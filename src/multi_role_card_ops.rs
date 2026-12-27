//! Multi-role counting foundation for multi-type cards such as D025
//! 魔女の踊り場 (Witch's Dance Floor).
//!
//! A multi-type card plays several roles at once (a sowable field, an
//! occupation, and a no-effect major-improvement fireplace), but per the
//! D-deck ruling it counts toward **at most one role in any single condition
//! check**. This module provides:
//! - [`CardRole`]: the roles a card can play.
//! - [`card_roles`]: resolve the roles provided by a played card.
//! - [`roles_satisfy_minimums`]: check whether per-role minimums can be met
//!   while counting each multi-type card toward at most one role.
//! - [`d025_definition`]: the D025 card definition.
//! - [`register_on_play_card_field`]: on-play virtual field creation for a
//!   multi-type field card.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::card_field::{register_card_field, CardFieldSpec};
use crate::cards::{CardDefinition, CardKind, PostPlayDestination};
use crate::model::Player;

/// A role a card can play for counting and prerequisite purposes.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum CardRole {
    #[default]
    Field,
    Occupation,
    MinorImprovement,
    MajorImprovement,
}

/// The set of roles a single card provides.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardRoleSet {
    pub roles: Vec<CardRole>,
}

/// Roles declared for multi-type cards, keyed by external card id.
///
/// The single-role-per-condition rule (BGG D-deck ruling #2555413) means a
/// multi-type card can only satisfy one of these roles for any one check;
/// this table merely declares which roles the card *is eligible* to play.
fn multi_type_role_table() -> BTreeMap<&'static str, Vec<CardRole>> {
    let mut table = BTreeMap::new();
    table.insert(
        "D025",
        vec![
            CardRole::Field,
            CardRole::Occupation,
            CardRole::MajorImprovement,
        ],
    );
    // D059 掘り土窯 (Earth Oven) prints 「小進歩または大進歩」: it is dealt
    // through its minor card back, so the runtime kind is MinorImprovement
    // while the card may also count as one major improvement.
    table.insert(
        "D059",
        vec![CardRole::MinorImprovement, CardRole::MajorImprovement],
    );
    // D060 大製陶所 (Large Pottery) prints 「小進歩または大進歩として扱う」:
    // the registry deals it through its minor card back, so the runtime
    // definition kind is MinorImprovement while the card may also count as
    // one major improvement whenever that is the favourable role.
    table.insert(
        "D060",
        vec![CardRole::MinorImprovement, CardRole::MajorImprovement],
    );
    // A060 東洋かまど (Oriental Fireplace) prints 「小進歩または大進歩」 and
    // is dealt/drafted as a Minor Improvement; it may count as one major
    // improvement instead whenever that role is favourable.
    table.insert(
        "A060",
        vec![CardRole::MinorImprovement, CardRole::MajorImprovement],
    );
    table
}

/// Resolve the roles provided by a played card.
///
/// Single-type cards contribute their one role. Multi-type cards contribute
/// every role they are eligible for; the caller is responsible for applying
/// the single-role-per-condition constraint via [`roles_satisfy_minimums`].
pub fn card_roles(definitions: &[CardDefinition], card_id: &str) -> Option<CardRoleSet> {
    // The declared multi-role table wins over the definition kind: a
    // multi-type card is dealt through one card back, so its runtime kind
    // does not describe every role it may play.
    if let Some(roles) = multi_type_role_table().get(card_id) {
        return Some(CardRoleSet {
            roles: roles.clone(),
        });
    }
    let def = definitions.iter().find(|d| d.id == card_id)?;
    let roles = match def.kind {
        CardKind::Occupation => vec![CardRole::Occupation],
        CardKind::MinorImprovement => vec![CardRole::MinorImprovement],
        CardKind::MultiType => Vec::new(),
    };
    Some(CardRoleSet { roles })
}

/// Whether a played card may be counted as a major improvement for a single
/// condition check. Only dual minor+major improvements (D060 大製陶所) do so;
/// the single-role-per-condition rule (BGG D-deck ruling #2555413) keeps every
/// such card to at most one role in any one check.
pub fn counts_as_major_improvement(definitions: &[CardDefinition], card_id: &str) -> bool {
    card_roles(definitions, card_id).is_some_and(|set| {
        set.roles.contains(&CardRole::MajorImprovement)
            && set.roles.contains(&CardRole::MinorImprovement)
    })
}

/// Major improvements in front of `player`: the purchased major improvements
/// plus any played dual minor+major improvement counted as one major. The
/// player picks the favourable role per check, so this count is the "counts
/// as a major improvement" reading while [`crate::cards::improvement_count_in_front`]
/// keeps counting the same card once overall.
pub fn major_improvement_count(definitions: &[CardDefinition], player: &Player) -> u32 {
    let dual = player
        .played_cards
        .iter()
        .filter(|id| counts_as_major_improvement(definitions, id))
        .count() as u32;
    player.improvements.len() as u32 + dual
}

/// Check whether `minimums` can be simultaneously satisfied by `played_cards`,
/// counting each multi-type card toward **at most one role**.
///
/// Single-role cards always contribute to their role. Multi-type cards are
/// assigned (by backtracking) to at most one of their eligible roles, or to
/// none. Returns `true` iff every `(role, minimum)` pair is met.
pub fn roles_satisfy_minimums(
    definitions: &[CardDefinition],
    played_cards: &[String],
    minimums: &[(CardRole, u32)],
) -> bool {
    let mut counts: BTreeMap<CardRole, u32> = BTreeMap::new();
    let mut multi: Vec<&str> = Vec::new();
    for id in played_cards {
        let Some(role_set) = card_roles(definitions, id) else {
            continue;
        };
        if role_set.roles.len() <= 1 {
            for role in role_set.roles {
                *counts.entry(role).or_default() += 1;
            }
        } else {
            multi.push(id);
        }
    }
    satisfy(&multi, definitions, &mut counts, minimums, 0)
}

fn satisfy(
    multi: &[&str],
    definitions: &[CardDefinition],
    counts: &mut BTreeMap<CardRole, u32>,
    minimums: &[(CardRole, u32)],
    idx: usize,
) -> bool {
    if idx == multi.len() {
        return minimums
            .iter()
            .all(|(role, minimum)| counts.get(role).copied().unwrap_or(0) >= *minimum);
    }
    let card_id = multi[idx];
    let roles = card_roles(definitions, card_id)
        .map(|set| set.roles)
        .unwrap_or_default();
    // Assign this multi-type card to each eligible role in turn.
    for &role in &roles {
        *counts.entry(role).or_default() += 1;
        if satisfy(multi, definitions, counts, minimums, idx + 1) {
            return true;
        }
        *counts.entry(role).or_default() -= 1;
    }
    // Or count it toward no role at all.
    satisfy(multi, definitions, counts, minimums, idx + 1)
}

/// D025 魔女の踊り場 (Witch's Dance Floor).
///
/// A 0-cost, 0-VP card playable only via a Minor Improvement action. It
/// enters the played area as a sowable field (not a field tile), an
/// occupation, and a no-effect major-improvement fireplace. It has no
/// inherent effect beyond its three roles.
pub fn d025_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D025".to_owned(),
        kind: CardKind::MultiType,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// When a multi-type card that doubles as a sowable field (currently only
/// D025) is played, register its virtual card field on the owner's farm so it
/// can be sown and harvested like a field.
///
/// Cards other than D025 are a no-op, so this is safe to call for any play.
///
/// Wired once per play from [`crate::card_zones::play_from_hand_in_round`],
/// the funnel every engine play path (action-space arms and granted-action
/// resolvers) goes through, so the field exists before any later Sow can
/// address it. Registration is idempotent by failing closed on a duplicate
/// (`card_field::register_card_field`), matching the printed one-copy deck.
pub fn register_on_play_card_field(player: &mut Player, card_id: &str) -> Result<(), String> {
    if card_id != "D025" {
        return Ok(());
    }
    register_card_field(player, CardFieldSpec::standard("D025"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn other_field_definition() -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: "OTHER_FIELD".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn definitions() -> Vec<CardDefinition> {
        vec![d025_definition(), other_field_definition()]
    }

    #[test]
    fn d025_is_multi_type_zero_cost_zero_points() {
        let def = d025_definition();
        assert_eq!(def.id, "D025");
        assert_eq!(def.kind, CardKind::MultiType);
        assert_eq!(def.cost, vec![]);
        assert_eq!(def.points, 0);
    }

    #[test]
    fn d025_roles_are_field_occupation_major_improvement() {
        let defs = definitions();
        let roles = card_roles(&defs, "D025").expect("D025 found");
        assert_eq!(
            roles.roles,
            vec![
                CardRole::Field,
                CardRole::Occupation,
                CardRole::MajorImprovement,
            ]
        );
    }

    #[test]
    fn single_type_cards_resolve_to_one_role() {
        let defs = definitions();
        assert_eq!(
            card_roles(&defs, "OTHER_FIELD")
                .expect("OTHER_FIELD found")
                .roles,
            vec![CardRole::MinorImprovement]
        );
    }

    #[test]
    fn d025_alone_satisfies_a_single_role_minimum() {
        let defs = definitions();
        assert!(roles_satisfy_minimums(
            &defs,
            &["D025".to_owned()],
            &[(CardRole::Field, 1)]
        ));
        assert!(roles_satisfy_minimums(
            &defs,
            &["D025".to_owned()],
            &[(CardRole::Occupation, 1)]
        ));
        assert!(roles_satisfy_minimums(
            &defs,
            &["D025".to_owned()],
            &[(CardRole::MajorImprovement, 1)]
        ));
    }

    #[test]
    fn d025_counts_toward_at_most_one_role_per_condition() {
        let defs = definitions();
        // D025 can be a field, an occupation, or a major improvement ...
        assert!(roles_satisfy_minimums(
            &defs,
            &["D025".to_owned()],
            &[(CardRole::Field, 1)]
        ));
        assert!(roles_satisfy_minimums(
            &defs,
            &["D025".to_owned()],
            &[(CardRole::Occupation, 1)]
        ));
        // ... but a single multi-type card cannot satisfy two different role
        // minimums at once (BGG D-deck ruling #2555413), and one card cannot
        // reach a minimum of 2 in one role.
        assert!(!roles_satisfy_minimums(
            &defs,
            &["D025".to_owned()],
            &[(CardRole::Field, 1), (CardRole::Occupation, 1)]
        ));
        assert!(!roles_satisfy_minimums(
            &defs,
            &["D025".to_owned()],
            &[(CardRole::Field, 2)]
        ));
    }

    #[test]
    fn register_on_play_card_field_registers_d025_field() {
        let mut player = Player::new(0, 2);
        register_on_play_card_field(&mut player, "D025").expect("register D025 field");
        let fields: Vec<String> = player
            .card_fields
            .iter()
            .map(|cf| cf.spec.card_id.clone())
            .collect();
        assert_eq!(fields, vec!["D025".to_owned()]);
    }

    #[test]
    fn register_on_play_card_field_is_no_op_for_other_cards() {
        let mut player = Player::new(0, 2);
        register_on_play_card_field(&mut player, "OTHER_FIELD").expect("no-op ok");
        assert!(player.card_fields.is_empty());
    }
}
