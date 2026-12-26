//! Unit tests extracted from `src/registry.rs`.

use super::*;
use crate::cards::CardKind;

#[test]
fn card_id_invalid_is_zero() {
    assert_eq!(CardId::INVALID.raw(), 0);
    assert!(!CardId::INVALID.is_valid());
}

#[test]
fn card_id_raw_roundtrip() {
    let id = CardId::from_raw(42);
    assert_eq!(id.raw(), 42);
    assert!(id.is_valid());
}

#[test]
fn canonical_external_ids_length() {
    let ids = canonical_external_ids();
    // A-D: 169 each, E: 168 = 844
    assert_eq!(ids.len(), 844);
    assert_eq!(ids[0], "A001");
    assert_eq!(ids[168], "A169");
    assert_eq!(ids[169], "B001");
    assert_eq!(ids[338], "C001");
    assert_eq!(ids[507], "D001");
    assert_eq!(ids[676], "E001");
    assert_eq!(ids[843], "E168");
}

#[test]
fn card_id_assignment_deterministic() {
    let ids = canonical_external_ids();
    // A001 -> 1, A002 -> 2, ..., E168 -> 844
    assert_eq!(ids.iter().position(|x| x == "A001").unwrap() + 1, 1);
    assert_eq!(ids.iter().position(|x| x == "A169").unwrap() + 1, 169);
    assert_eq!(ids.iter().position(|x| x == "B001").unwrap() + 1, 170);
    assert_eq!(ids.iter().position(|x| x == "E168").unwrap() + 1, 844);
}

#[test]
fn registry_builder_basic() {
    let review = CardReview::unverified("A001");
    let registry = CardRegistryBuilder::new()
        .add_card(
            "A001".into(),
            CardKind::Occupation,
            vec![],
            0,
            vec![],
            None,
            PostPlayDestination::PlayedArea,
            review,
        )
        .unwrap()
        .freeze()
        .unwrap();

    assert_eq!(registry.len(), 1);
    assert_eq!(registry.card_id("A001"), Some(CardId::from_raw(1)));
    assert_eq!(registry.external_id(CardId::from_raw(1)), Some("A001"));
    assert!(registry.get(CardId::from_raw(1)).is_some());
    assert!(registry.get(CardId::from_raw(2)).is_none());
}

#[test]
fn registry_rejects_unknown_external_id() {
    let review = CardReview::unverified("Z999");
    let err = CardRegistryBuilder::new()
        .add_card(
            "Z999".into(),
            CardKind::Occupation,
            vec![],
            0,
            vec![],
            None,
            PostPlayDestination::PlayedArea,
            review,
        )
        .unwrap_err();
    assert!(matches!(err, RegistryBuildError::UnknownExternalId(_)));
}

#[test]
fn registry_rejects_duplicate_external_id() {
    let review = CardReview::unverified("A001");
    let err = CardRegistryBuilder::new()
        .add_card(
            "A001".into(),
            CardKind::Occupation,
            vec![],
            0,
            vec![],
            None,
            PostPlayDestination::PlayedArea,
            review.clone(),
        )
        .unwrap()
        .add_card(
            "A001".into(),
            CardKind::MinorImprovement,
            vec![],
            0,
            vec![],
            None,
            PostPlayDestination::PlayedArea,
            review,
        )
        .unwrap_err();
    assert!(matches!(err, RegistryBuildError::DuplicateExternalId(_)));
}

#[test]
fn registry_digest_deterministic() {
    let review = CardReview::unverified("A001");
    let reg1 = CardRegistryBuilder::new()
        .add_card(
            "A001".into(),
            CardKind::Occupation,
            vec![],
            0,
            vec![],
            None,
            PostPlayDestination::PlayedArea,
            review.clone(),
        )
        .unwrap()
        .freeze()
        .unwrap();
    let reg2 = CardRegistryBuilder::new()
        .add_card(
            "A001".into(),
            CardKind::Occupation,
            vec![],
            0,
            vec![],
            None,
            PostPlayDestination::PlayedArea,
            review,
        )
        .unwrap()
        .freeze()
        .unwrap();
    assert_eq!(reg1.digest(), reg2.digest());
}

#[test]
fn registry_digest_changes_on_mutation() {
    let review1 = CardReview::unverified("A001");
    let review2 = CardReview::unverified("A002");
    let reg1 = CardRegistryBuilder::new()
        .add_card(
            "A001".into(),
            CardKind::Occupation,
            vec![],
            0,
            vec![],
            None,
            PostPlayDestination::PlayedArea,
            review1,
        )
        .unwrap()
        .freeze()
        .unwrap();
    let reg2 = CardRegistryBuilder::new()
        .add_card(
            "A002".into(),
            CardKind::Occupation,
            vec![],
            0,
            vec![],
            None,
            PostPlayDestination::PlayedArea,
            review2,
        )
        .unwrap()
        .freeze()
        .unwrap();
    assert_ne!(reg1.digest(), reg2.digest());
}

#[test]
fn add_card_indexes_exact_event_buckets() {
    use crate::cards::{
        CardEffect, HarvestFieldRule, PassiveRule, PlowFieldTrigger, SpendResourceTrigger,
    };
    use crate::model::{Good, Space};

    let mut builder = CardRegistryBuilder::new();
    for (id, effects) in [
        (
            "A001",
            vec![CardEffect::AfterWorkerGain {
                space: Space::Forest,
                good: Good::Wood,
                amount: 1,
            }],
        ),
        (
            "A002",
            vec![CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 1,
            }],
        ),
        (
            "A003",
            vec![CardEffect::StartRoundGain {
                good: Good::Wood,
                amount: 1,
                house: None,
                rooms: None,
            }],
        ),
        (
            "A004",
            vec![CardEffect::HarvestFieldGain {
                rule: HarvestFieldRule::MixedFields,
                good: Good::Food,
                amount: 1,
            }],
        ),
        // Both effects register for worker placement. Granted sows also
        // need their own dispatch when no worker was placed.
        (
            "A005",
            vec![
                CardEffect::AfterSowGainPerDistinctCropIncludingGrants { amount: 1 },
                CardEffect::Passive {
                    rule: PassiveRule::SpecialFoodFirstAccumulationLivestock,
                },
            ],
        ),
        (
            "A006",
            vec![CardEffect::Passive {
                rule: PassiveRule::HousingSpace(1),
            }],
        ),
        (
            "A007",
            vec![CardEffect::PlowField {
                trigger: PlowFieldTrigger::AfterMajorImprovement,
                amount: 1,
                optional: false,
                once_per_game: false,
                cost: None,
            }],
        ),
        (
            "A008",
            vec![CardEffect::SpendResource {
                trigger: SpendResourceTrigger::AfterBakeBread,
                options: vec![],
                optional: true,
            }],
        ),
    ] {
        builder = builder
            .add_card(
                id.into(),
                CardKind::Occupation,
                vec![],
                0,
                effects,
                None,
                PostPlayDestination::PlayedArea,
                CardReview::unverified(id),
            )
            .unwrap();
    }
    let registry = builder.freeze().unwrap();
    for &kind in EventKind::all() {
        let expected: &[CardId] = match kind {
            EventKind::WorkerPlaced => &[CardId(1), CardId(5), CardId(5)],
            EventKind::CardPlayed => &[CardId(2)],
            EventKind::RoundStart => &[CardId(3)],
            EventKind::Harvest => &[CardId(4)],
            EventKind::AfterSow => &[CardId(5)],
            EventKind::ClayConstruction => &[CardId(7)],
            EventKind::AfterBakeBread => &[CardId(8)],
            _ => &[],
        };
        assert_eq!(registry.event_candidates(kind), expected, "{kind:?}");
    }
}

#[test]
fn pool_official_vs_experimental() {
    let review_verified = CardReview {
        card_id: "A001".into(),
        review_status: ReviewStatus::Verified,
        eligible_at_2: Eligibility::Yes,
        eligible_at_3: Eligibility::Yes,
        eligible_at_4: Eligibility::Yes,
    };
    // Unverified cards are still eligible in experimental mode; they just
    // aren't official. Set eligibility to Yes so experimental includes them.
    let review_unverified = CardReview {
        card_id: "A002".into(),
        review_status: ReviewStatus::Unverified,
        eligible_at_2: Eligibility::Yes,
        eligible_at_3: Eligibility::No,
        eligible_at_4: Eligibility::No,
    };

    let registry = CardRegistryBuilder::new()
        .add_card(
            "A001".into(),
            CardKind::Occupation,
            vec![],
            0,
            vec![],
            None,
            PostPlayDestination::PlayedArea,
            review_verified,
        )
        .unwrap()
        .add_card(
            "A002".into(),
            CardKind::Occupation,
            vec![],
            0,
            vec![],
            None,
            PostPlayDestination::PlayedArea,
            review_unverified,
        )
        .unwrap()
        .freeze()
        .unwrap();

    let pool = CardPool::new(&registry, 2);
    assert_eq!(pool.eligible(), &[CardId::from_raw(1), CardId::from_raw(2)]);
}

#[test]
fn pool_digest_deterministic() {
    let review = CardReview::unverified("A001");
    let registry = CardRegistryBuilder::new()
        .add_card(
            "A001".into(),
            CardKind::Occupation,
            vec![],
            0,
            vec![],
            None,
            PostPlayDestination::PlayedArea,
            review,
        )
        .unwrap()
        .freeze()
        .unwrap();

    let pool1 = CardPool::new(&registry, 2);
    let pool2 = CardPool::new(&registry, 2);
    assert_eq!(pool1.digest(), pool2.digest());
}

#[test]
fn default_registry_builds() {
    let registry = build_default_registry().unwrap();
    assert!(registry.len() >= 30); // At least the 30 verified basic cards
    assert!(!registry.digest().is_empty());
}

#[test]
fn e026_stays_in_the_catalog_but_not_in_normal_deals_until_the_offer_is_live() {
    let registry = build_default_registry().unwrap();
    let sundial = registry
        .get_by_external("E026")
        .expect("keep the Sundial definition in the registry");
    assert!(sundial.effects.iter().any(|effect| matches!(
        effect,
        crate::cards::CardEffect::WorkPhaseEndOfferSow { .. }
    )));
    assert!(crate::cards::card_set_full_catalog()
        .definition("E026")
        .is_some());
    for players in 2..=4 {
        assert!(!CardPool::new(&registry, players)
            .eligible()
            .contains(&sundial.id));
        assert!(crate::cards::card_set_for_game(players, true)
            .definition("E026")
            .is_none());
    }
}

#[test]
fn card_set_compat_adapters() {
    let registry = build_default_registry().unwrap();
    let pool = CardPool::new(&registry, 2);

    let set_from_pool = card_set_from_pool(&registry, &pool);
    let set_from_registry = card_set_from_registry(&registry);

    // Pool set should be subset of registry set
    assert!(set_from_pool.definitions.len() <= set_from_registry.definitions.len());
}

#[test]
fn card_id_roundtrip_all_known_ids() {
    let registry = build_default_registry().unwrap();
    for card in registry.iter() {
        let external = &card.external_id;
        let card_id = registry.card_id(external).unwrap();
        let back = registry.external_id(card_id).unwrap();
        assert_eq!(external, back, "round-trip failed for {external}");
    }
}

#[test]
fn future_card_addition_preserves_existing_ids() {
    // This test documents the guarantee: adding a new card (e.g., "E169")
    // must not change existing CardId assignments.
    // The canonical list is fixed at compile time; new cards would need
    // a new canonical list version, but existing mappings stay stable.
    let ids = canonical_external_ids();
    // A001 is always 1
    assert_eq!(ids.iter().position(|x| x == "A001").unwrap(), 0);
    // E168 is always 844
    assert_eq!(ids.iter().position(|x| x == "E168").unwrap(), 843);
}

#[test]
fn use_limit_preserved_through_registry_to_card_set_round_trip() {
    let review = CardReview::unverified("A001");
    let registry = CardRegistryBuilder::new()
        .add_card(
            "A001".into(),
            CardKind::Occupation,
            vec![],
            0,
            vec![],
            Some(3),
            PostPlayDestination::PlayedArea,
            review.clone(),
        )
        .unwrap()
        .add_card(
            "A002".into(),
            CardKind::MinorImprovement,
            vec![],
            0,
            vec![],
            None,
            PostPlayDestination::PlayedArea,
            review,
        )
        .unwrap()
        .freeze()
        .unwrap();

    let set = card_set_from_registry(&registry);

    let a001 = set.definition("A001").unwrap();
    assert_eq!(a001.use_limit, Some(3));
    let a002 = set.definition("A002").unwrap();
    assert_eq!(a002.use_limit, None);

    // Round-trip equivalence: RegisteredCard -> CardDefinition -> CardSet
    // preserves use_limit losslessly.
    for card in registry.iter() {
        let def = card.to_card_definition();
        let found = set.definition(&card.external_id).unwrap();
        assert_eq!(
            def.use_limit, found.use_limit,
            "use_limit mismatch for {}",
            card.external_id
        );
    }
}
