
    if players < 4 {
        return vec![];
    }
    fn card(
        id: &str,
        kind: CardKind,
        cost: Vec<(Good, u32)>,
        effects: Vec<CardEffect>,
    ) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind,
            cost,
            points: 0,
            effects,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }
    }
    let occupation = CardKind::Occupation;
    vec![
        // C154 双子の研究者 (Twin Researcher): printed text — each time the
        // owner uses one of the two accumulation spaces for the same type of
        // good that contain exactly the same number of goods, the owner may
        // pay 1 food to buy 1 bonus point (optional, every use, permanent).
        // Eligible at 4+ players only (MinimumPlayers(4)), deliberately NOT
        // in verified_basic_card_set. The pair comparison runs against the
        // goods each space held BEFORE the use's take
        // (DispatchContext::previous_accumulations; human decisions of
        // 2026-12-08: any equal pair qualifies, goods actually placed are
        // compared, not nominal expectations).
        card(
            "C154",
            occupation,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterWorkerAccumulationPairBuyPoints {
                    cost: (Good::Food, 1),
                    points: 1,
                },
            ],
        ),
    ]
