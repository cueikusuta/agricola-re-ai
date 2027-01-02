//! E088 柵作りの達人 (Master Fencer) opening channel.
//!
//! Live decisions use the round-opening queue and the same plan shape as a
//! pre-recorded plan, so a paused offer, a saved game and the recorded
//! resolution all describe the same build.
//!
//! The owner chooses the printed wood tier **and** the exact fence layout. The
//! layout is a canonical Build Fences payload ([`Detail::Fence`] or
//! [`Detail::FenceDetailed`]) with the complete new regions of every changed
//! pasture and, for a split of an occupied pasture, the animal allocation. The
//! engine then validates the printed flat wood price against the printed number
//! of segments, edge connectivity, preserved fences, the 15-segment limit and
//! animal conservation through
//! [`crate::engine::build_pastures_at_printed_fence_price`].
//!
//! Three callers share [`consume`]:
//! - a live offer answered with an exact layout (the resolution echoes the
//!   chosen layout into the receipt and into the recorded resolution log),
//! - a plan recorded in advance, which stores the same receipt,
//! - a legacy tier-only receipt (`"2:3"` / `"3:4"`), which falls back to the
//!   deterministic first legal layout for that tier.

use super::{
    Game, Player, RoundBoundaryOffer, RoundBoundaryOfferKind, RoundBoundaryQueue,
    RoundBoundaryResolution, RoundBoundaryStage,
};
use crate::engine::{Detail, PastureOccupancy};
use crate::future_delivery_ops::RoundStartPlanChoice;
use crate::hints::FenceProposal;
use crate::model::{House, Pasture, Tile, FARM_CELLS};
use serde::{Deserialize, Serialize};

/// Upper bound on the layouts quoted to the owner (and on the layouts the
/// headless default may search), so a farm with many equivalent cells cannot
/// flood the editor or the CPU path.
const MAX_LAYOUTS: usize = 12;

/// The exact fence layout of one E088 build: complete new regions for every
/// changed pasture plus the explicit animal allocation a split requires.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Layout {
    pub regions: Vec<Vec<usize>>,
    pub occupancy: Option<Vec<PastureOccupancy>>,
}

impl Layout {
    /// The canonical Build Fences detail this layout is expressed as.
    pub(crate) fn detail(&self) -> Detail {
        match &self.occupancy {
            Some(occupancy) => Detail::FenceDetailed {
                pastures: self.regions.clone(),
                occupancy: occupancy.clone(),
            },
            None => Detail::Fence {
                pastures: self.regions.clone(),
            },
        }
    }

    /// Reads a layout out of an owner answer. Any other detail kind is refused.
    pub(crate) fn from_detail(detail: &Detail) -> Option<Self> {
        match detail {
            Detail::Fence { pastures } => Some(Self {
                regions: pastures.clone(),
                occupancy: None,
            }),
            Detail::FenceDetailed {
                pastures,
                occupancy,
            } => Some(Self {
                regions: pastures.clone(),
                occupancy: Some(occupancy.clone()),
            }),
            _ => None,
        }
    }
}

/// Receipt stored in `Player::round_start_plans` (and echoed by the recorded
/// resolution) for one E088 choice: the tier and the exact layout it bought.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Receipt {
    wood: u32,
    fences: u32,
    fence: Detail,
}

fn receipt_key(wood: u32, fences: u32, layout: &Layout) -> String {
    let receipt = Receipt {
        wood,
        fences,
        fence: layout.detail(),
    };
    // `Detail` and the numbers are plain serde values, so this cannot fail;
    // fall back to the tier-only key if it ever does.
    serde_json::to_string(&receipt).unwrap_or_else(|_| format!("{wood}:{fences}"))
}

/// A parsed round-start receipt.
struct ParsedReceipt {
    wood: u32,
    fences: u32,
    /// The exact recorded layout. `None` is the legacy tier-only key, which is
    /// resolved to the deterministic first legal layout of that tier.
    layout: Option<Layout>,
}

/// Reads a receipt. A JSON receipt that does not carry a Build Fences layout is
/// refused outright instead of silently falling back to a default build.
fn parse_receipt(key: &str) -> Option<ParsedReceipt> {
    if let Ok(receipt) = serde_json::from_str::<Receipt>(key) {
        let layout = Layout::from_detail(&receipt.fence)?;
        return Some(ParsedReceipt {
            wood: receipt.wood,
            fences: receipt.fences,
            layout: Some(layout),
        });
    }
    let (wood, fences) = key.split_once(':')?;
    Some(ParsedReceipt {
        wood: wood.parse().ok()?,
        fences: fences.parse().ok()?,
        layout: None,
    })
}

/// Printed fence count of `wood` in the card's `(wood, fences)` tier list.
fn tier_fences(options: &[(u32, u32)], wood: u32) -> Option<u32> {
    options
        .iter()
        .find(|(cost, _)| *cost == wood)
        .map(|(_, fences)| *fences)
}

pub(super) fn enqueue(game: &Game, planned: &[usize], queue: &mut RoundBoundaryQueue) {
    let Some(card) = game.card_set.definition("E088") else {
        return;
    };
    let Some(tiers) = card.effects.iter().find_map(|effect| match effect {
        crate::cards::CardEffect::StartRoundBuildFencesIfStoneHouse { options } => Some(options),
        _ => None,
    }) else {
        return;
    };
    for player in &game.public.players {
        let Some(played_order) = player.played_cards.iter().position(|id| id == "E088") else {
            continue;
        };
        if planned.contains(&player.id) {
            continue;
        }
        let options: Vec<_> = tiers
            .iter()
            .copied()
            .filter(|&(wood, fences)| !layouts(player, wood, fences).is_empty())
            .collect();
        if !options.is_empty() {
            queue.enqueue(RoundBoundaryOffer {
                stage: RoundBoundaryStage::BeforeRoundStart,
                player: player.id,
                card_id: "E088".into(),
                played_order,
                kind: RoundBoundaryOfferKind::FenceMaster { options },
                optional: true,
            });
        }
    }
}

/// Answers a live offer. The owner-supplied layout is validated atomically, and
/// its exact regions/occupancy are written into the round-start plan receipt
/// before the build commits, so the pause, the save and the replay agree.
pub(super) fn resolve(
    player: &mut Player,
    round: u8,
    options: &[(u32, u32)],
    resolution: RoundBoundaryResolution,
) -> Result<(), String> {
    if !player.played_cards.iter().any(|id| id == "E088") {
        return Err("stale E088 offer".into());
    }
    let (wood, asked_layout) = match resolution {
        RoundBoundaryResolution::Decline => {
            player.record_round_start_plan("E088", round, RoundStartPlanChoice::Skip);
            return Ok(());
        }
        RoundBoundaryResolution::BuildFences { wood, detail } => {
            let layout = detail
                .as_ref()
                .map(|detail| {
                    Layout::from_detail(detail)
                        .ok_or_else(|| "E088 requires a Build Fences layout".to_string())
                })
                .transpose()?;
            (wood, layout)
        }
        _ => return Err("invalid E088 answer".into()),
    };
    let fences = tier_fences(options, wood).ok_or("invalid E088 tier")?;
    // No layout in the answer is the headless/CPU default: the deterministic
    // first legal layout of the tier, recorded as an exact receipt below.
    let layout = match asked_layout {
        Some(layout) => layout,
        None => first_layout(player, wood, fences).ok_or("E088 has no legal layout")?,
    };
    let mut trial = player.clone();
    trial.record_round_start_plan(
        "E088",
        round,
        RoundStartPlanChoice::Select(receipt_key(wood, fences, &layout)),
    );
    if !consume(&mut trial, round, options) {
        return Err("E088 layout is not legal for this farm".into());
    }
    *player = trial;
    Ok(())
}

/// Applies the recorded plan for `round`. Consumes the plan in every outcome
/// (declined, illegal, or built), exactly like the printed once-per-round
/// choice, and reports whether the state was changed as recorded.
pub(crate) fn consume(player: &mut Player, round: u8, options: &[(u32, u32)]) -> bool {
    let key = match player.take_round_start_plan("E088", round) {
        Some(RoundStartPlanChoice::Skip) => return true,
        Some(RoundStartPlanChoice::Select(key)) => key,
        _ => return false,
    };
    let Some(receipt) = parse_receipt(&key) else {
        return false;
    };
    // The receipt must name a printed tier with the printed number of segments.
    if tier_fences(options, receipt.wood) != Some(receipt.fences) {
        return false;
    }
    let Some(layout) = receipt
        .layout
        .or_else(|| first_layout(player, receipt.wood, receipt.fences))
    else {
        return false;
    };
    match apply(player, receipt.wood, receipt.fences, &layout) {
        Ok(next) => {
            *player = next;
            true
        }
        Err(_) => false,
    }
}

/// Canonical Build Fences proposals for the Web editor, quoted at the printed
/// flat wood price so the preview and the settlement cannot disagree.
pub(crate) fn proposals(player: &Player, wood: u32, fences: u32) -> Vec<FenceProposal> {
    layouts(player, wood, fences)
        .into_iter()
        .map(|layout| {
            let kind = if layout
                .regions
                .iter()
                .flatten()
                .any(|cell| matches!(player.farm[*cell].tile, Tile::Pasture { .. }))
            {
                "split"
            } else if layout.regions.iter().flatten().any(|cell| {
                crate::model::neighbors(*cell)
                    .into_iter()
                    .any(|adj| matches!(player.farm[adj].tile, Tile::Pasture { .. }))
            }) {
                "extend"
            } else {
                "new"
            };
            FenceProposal {
                pastures: layout.regions,
                occupancy: layout.occupancy,
                // The printed tier price, never the per-segment charge.
                cost_wood: wood,
                kind: kind.into(),
            }
        })
        .collect()
}

/// The deterministic first legal layout of a printed tier. This is the layout a
/// legacy tier-only receipt and the headless default use.
pub(crate) fn first_layout(player: &Player, wood: u32, fences: u32) -> Option<Layout> {
    layouts(player, wood, fences).into_iter().next()
}

/// Every legal layout of a printed tier, in a deterministic order: the printed
/// price must buy exactly `fences` new segments, the house must be stone and
/// the animals must be conserved.
pub(crate) fn layouts(player: &Player, wood: u32, fences: u32) -> Vec<Layout> {
    if player.house != House::Stone {
        return Vec::new();
    }
    let mut out = Vec::new();
    for layout in candidate_layouts(player, fences) {
        if apply(player, wood, fences, &layout).is_ok() {
            out.push(layout);
            if out.len() == MAX_LAYOUTS {
                break;
            }
        }
    }
    out
}

/// Commits one layout through the canonical printed-price builder.
fn apply(player: &Player, wood: u32, fences: u32, layout: &Layout) -> Result<Player, String> {
    if player.house != House::Stone {
        return Err("E088 requires a stone house".into());
    }
    let mut trial = player.clone();
    crate::engine::build_pastures_at_printed_fence_price(
        &mut trial,
        &layout.regions,
        layout.occupancy.as_deref(),
        wood,
        fences,
    )?;
    Ok(trial)
}

/// Geometric candidates for the printed tier, in the deterministic order the
/// card used before the owner could pick: single cells next to existing
/// pastures first, then connected subsets of one pasture or of the vacant land
/// combined up to the printed segment count.
fn candidate_layouts(player: &Player, fences: u32) -> Vec<Layout> {
    let empty = |&cell: &usize| matches!(player.farm[cell].tile, Tile::Empty);
    let mut out: Vec<Layout> = Vec::new();
    let mut seen: Vec<Vec<Vec<usize>>> = Vec::new();
    let mut push = |regions: Vec<Vec<usize>>, out: &mut Vec<Layout>| {
        if seen.contains(&regions) {
            return;
        }
        let occupancy = split_allocation(player, &regions);
        seen.push(regions.clone());
        out.push(Layout { regions, occupancy });
    };
    // A single adjacent cell can add three edges. Two adjacent empty cells
    // sharing two edges with existing pastures can add four as one region.
    for cell in (0..FARM_CELLS).filter(empty) {
        push(vec![vec![cell]], &mut out);
        for neighbor in crate::model::neighbors(cell)
            .into_iter()
            .filter(empty)
            .filter(|&neighbor| neighbor > cell)
        {
            push(vec![vec![cell, neighbor]], &mut out);
            push(vec![vec![cell], vec![neighbor]], &mut out);
        }
    }
    // With no old fences, more segments can only enclose one region.
    if player.pastures.is_empty() {
        return out;
    }
    // A region cannot cross an old fence. Enumerate connected subsets
    // separately within each pasture and on the remaining vacant land.
    let vacant: Vec<_> = (0..FARM_CELLS).filter(empty).collect();
    let mut candidates: Vec<(Vec<usize>, u64)> = Vec::new();
    for group in player
        .pastures
        .iter()
        .map(|pasture| &pasture.cells)
        .chain(std::iter::once(&vacant))
    {
        for mask in 1..(1usize << group.len()) {
            let cells: Vec<_> = group
                .iter()
                .enumerate()
                .filter_map(|(i, &cell)| (mask & (1 << i) != 0).then_some(cell))
                .collect();
            let border = crate::model::pasture_border(&cells);
            let mut added = 0u64;
            for &(a, b) in border.difference(&player.fences) {
                // Two bits per lattice vertex for its right and down edges.
                added |= 1 << (2 * a + u8::from(b == a + 1));
            }
            if added == 0 || added.count_ones() > fences {
                continue;
            }
            if crate::farm_geometry::connected_components(&cells).len() == 1 {
                candidates.push((cells, added));
            }
        }
    }
    combine(
        &candidates,
        fences,
        0,
        &mut Vec::new(),
        &mut |regions: &[Vec<usize>]| push(regions.to_vec(), &mut out),
    );
    out
}

/// Collects every combination of non-overlapping candidates whose new segments
/// add up to exactly `fences`. The other half of a split can share every new
/// edge, so a candidate whose edges are already covered is still usable.
fn combine(
    candidates: &[(Vec<usize>, u64)],
    fences: u32,
    edges: u64,
    regions: &mut Vec<Vec<usize>>,
    found: &mut impl FnMut(&[Vec<usize>]),
) {
    if edges.count_ones() == fences && !regions.is_empty() {
        found(regions);
    }
    for (i, (cells, added)) in candidates.iter().enumerate() {
        let next = edges | added;
        if next.count_ones() > fences || regions.iter().flatten().any(|cell| cells.contains(cell)) {
            continue;
        }
        regions.push(cells.clone());
        combine(&candidates[i + 1..], fences, next, regions, found);
        regions.pop();
    }
}

/// Animal allocation for the changed pastures of a layout. An occupied pasture
/// that is split or merged needs an explicit allocation; the canonical builder
/// refuses an automatic relocation in that case.
fn split_allocation(player: &Player, regions: &[Vec<usize>]) -> Option<Vec<PastureOccupancy>> {
    let mut remaining: Vec<_> = player.pastures.iter().map(|p| p.quantity).collect();
    let mut allocation = Vec::new();
    let mut occupied = false;
    for cells in regions {
        let mut value = PastureOccupancy {
            animal: None,
            quantity: 0,
        };
        if let Some(index) = player
            .pastures
            .iter()
            .position(|pasture| pasture.cells.contains(&cells[0]))
        {
            let mut part: Pasture = player.pastures[index].clone();
            part.cells.clone_from(cells);
            value.quantity = remaining[index].min(player.pasture_capacity(&part));
            remaining[index] -= value.quantity;
            if value.quantity > 0 {
                occupied = true;
                value.animal = part.animal;
            }
        } else {
            for &cell in cells {
                if let Some(animal) = player.farm[cell].stable_animal {
                    value.animal = Some(animal);
                    value.quantity += 1;
                }
            }
        }
        allocation.push(value);
    }
    occupied.then_some(allocation)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARD: &str = "E088";
    const TIERS: [(u32, u32); 2] = [(2, 3), (3, 4)];

    /// A stone-house E088 owner with one fenced two-cell pasture on cells 7 and
    /// 8. A one-cell pasture fenced on all four sides can only grow by three or
    /// five segments per adjacent cell, so the printed four-fence tier needs a
    /// pasture whose two upper borders are already fenced; with this shape both
    /// printed tiers have several exact layouts.
    fn owner() -> Player {
        let mut player = Player::new(0, 0);
        player.played_cards.push(CARD.to_owned());
        player.house = House::Stone;
        player.supply.wood = 8;
        for cell in [7, 8] {
            player.farm[cell].tile = Tile::Pasture { id: 0 };
        }
        player.pastures.push(Pasture {
            id: 0,
            cells: vec![7, 8],
            animal: None,
            quantity: 0,
        });
        player.fences.extend(crate::model::pasture_border(&[7, 8]));
        player
    }

    #[test]
    fn e088_offers_only_layouts_that_add_the_printed_segments() {
        let player = owner();
        let before = player.fences.clone();
        let mut offered = 0;
        for &(wood, fences) in &TIERS {
            let found = layouts(&player, wood, fences);
            if found.is_empty() {
                // A farm shape can make a printed tier geometrically
                // impossible; the offer then omits it instead of quoting a
                // price it cannot settle.
                continue;
            }
            offered += 1;
            assert!(
                found.len() > 1,
                "{wood}:{fences} must allow several layouts"
            );
            for layout in &found {
                let built = apply(&player, wood, fences, layout).expect("legal layout");
                assert_eq!(
                    built.fences.len(),
                    before.len() + fences as usize,
                    "{wood}:{fences} must add exactly {fences} segments"
                );
                assert_eq!(built.supply.wood, player.supply.wood - wood);
                assert!(before.is_subset(&built.fences), "old fences are preserved");
            }
        }
        assert!(offered > 0, "the fixture must offer a printed tier");
    }

    #[test]
    fn e088_quotes_the_printed_price_and_never_the_segment_charge() {
        let player = owner();
        for &(wood, fences) in &TIERS {
            for proposal in proposals(&player, wood, fences) {
                assert_eq!(proposal.cost_wood, wood, "the printed price is quoted");
                let layout = Layout {
                    regions: proposal.pastures.clone(),
                    occupancy: proposal.occupancy.clone(),
                };
                let built = apply(&player, wood, fences, &layout).expect("quoted layout is legal");
                assert_eq!(built.supply.wood, player.supply.wood - proposal.cost_wood);
                assert_eq!(built.fences.len(), player.fences.len() + fences as usize);
            }
        }
    }

    #[test]
    fn e088_answers_the_owners_exact_layout() {
        let player = owner();
        let found = layouts(&player, 2, 3);
        let first = apply(&player, 2, 3, &found[0]).unwrap();
        let (other, second) = found
            .iter()
            .skip(1)
            .find_map(|layout| {
                let built = apply(&player, 2, 3, layout).unwrap();
                (built.fences != first.fences).then_some((layout, built))
            })
            .expect("a second, distinct layout exists");

        for (layout, expected) in [(&found[0], &first), (other, &second)] {
            let mut resolved = player.clone();
            resolve(
                &mut resolved,
                3,
                &TIERS,
                RoundBoundaryResolution::BuildFences {
                    wood: 2,
                    detail: Some(layout.detail()),
                },
            )
            .expect("the owner's own layout is accepted");
            assert_eq!(resolved.fences, expected.fences);
            assert_eq!(resolved.supply.wood, 6);
            assert_eq!(resolved.pastures, expected.pastures);
            assert!(
                !resolved
                    .round_start_plans
                    .plans_by_card_and_round
                    .contains_key(CARD),
                "the plan is consumed exactly once"
            );
        }
    }

    #[test]
    fn e088_refuses_a_layout_that_does_not_match_the_printed_tier() {
        let player = owner();
        let original = player.clone();
        // A layout of one printed tier can never settle another one, in either
        // direction: the printed price covers exactly its own segment count.
        let mut checked = 0;
        for (receipt, bought) in [((2, 3), (3, 4)), ((3, 4), (2, 3))] {
            let Some(layout) = first_layout(&player, bought.0, bought.1) else {
                continue;
            };
            let mut resolved = player.clone();
            assert!(
                resolve(
                    &mut resolved,
                    3,
                    &TIERS,
                    RoundBoundaryResolution::BuildFences {
                        wood: receipt.0,
                        detail: Some(layout.detail()),
                    },
                )
                .is_err(),
                "{receipt:?} must not buy the {bought:?} layout"
            );
            assert_eq!(resolved.supply.wood, original.supply.wood);
            assert_eq!(resolved.fences, original.fences);
            checked += 1;
        }
        assert!(checked > 0, "the fixture buys a printed tier");

        // A tier the farm cannot use is refused as well.
        let mut refused = player.clone();
        assert!(resolve(
            &mut refused,
            3,
            &[(3, 4)],
            RoundBoundaryResolution::BuildFences {
                wood: 2,
                detail: Some(layouts(&player, 2, 3)[0].detail()),
            },
        )
        .is_err());
        assert_eq!(refused.fences, original.fences);

        // So is a detail that is not a Build Fences payload.
        let mut wrong_kind = player.clone();
        assert!(resolve(
            &mut wrong_kind,
            3,
            &TIERS,
            RoundBoundaryResolution::BuildFences {
                wood: 2,
                detail: Some(Detail::Plow { cell: 0 }),
            },
        )
        .is_err());
        assert_eq!(wrong_kind.fences, original.fences);
    }

    #[test]
    fn e088_decline_and_the_headless_default_change_only_what_they_record() {
        let player = owner();
        let mut declined = player.clone();
        resolve(&mut declined, 3, &TIERS, RoundBoundaryResolution::Decline).unwrap();
        assert_eq!(declined.fences, player.fences);
        assert_eq!(declined.supply.wood, player.supply.wood);

        // No detail is the headless/CPU default: the deterministic first layout
        // of the offered tier, still recorded as an exact receipt.
        let (wood, fences) = TIERS
            .iter()
            .copied()
            .find(|&(wood, fences)| !layouts(&player, wood, fences).is_empty())
            .expect("the fixture offers a printed tier");
        let first = first_layout(&player, wood, fences).expect("the tier has a first layout");
        let auto = apply(&player, wood, fences, &first).unwrap();
        let mut default = player.clone();
        resolve(
            &mut default,
            3,
            &TIERS,
            RoundBoundaryResolution::BuildFences { wood, detail: None },
        )
        .unwrap();
        assert_eq!(default.fences, auto.fences);
        assert_eq!(default.supply.wood, player.supply.wood - wood);
    }

    #[test]
    fn e088_saved_receipts_replay_the_same_layout_and_legacy_tiers_stay_legal() {
        let player = owner();
        let chosen = layouts(&player, 2, 3)[1].clone();
        let expected = apply(&player, 2, 3, &chosen).unwrap();
        let key = receipt_key(2, 3, &chosen);

        let mut recorded = player.clone();
        recorded.record_round_start_plan(CARD, 4, RoundStartPlanChoice::Select(key.clone()));
        let parsed = parse_receipt(&key).expect("the receipt parses");
        assert_eq!((parsed.wood, parsed.fences), (2, 3));
        assert_eq!(parsed.layout, Some(chosen.clone()));
        assert!(consume(&mut recorded, 4, &TIERS));
        assert_eq!(recorded.fences, expected.fences);
        assert_eq!(recorded.pastures, expected.pastures);

        // A tampered receipt cannot buy a different layout than it records.
        let mut tampered = player.clone();
        tampered.record_round_start_plan(
            CARD,
            4,
            RoundStartPlanChoice::Select(format!(
                "{{\"wood\":2,\"fences\":3,\"fence\":{}}}",
                serde_json::to_string(&Detail::Plow { cell: 0 }).unwrap()
            )),
        );
        assert!(!consume(&mut tampered, 4, &TIERS));
        assert_eq!(tampered.fences, player.fences);

        // Legacy tier-only receipts still pick the deterministic first layout.
        let legacy_expected = apply(&player, 2, 3, &layouts(&player, 2, 3)[0]).unwrap();
        let mut legacy = player.clone();
        legacy.record_round_start_plan(CARD, 4, RoundStartPlanChoice::Select("2:3".into()));
        assert!(consume(&mut legacy, 4, &TIERS));
        assert_eq!(legacy.fences, legacy_expected.fences);
    }

    /// Declines the pending round-opening "may", as an ordinary player may.
    fn decline_opening(game: &mut Game) {
        let pending = game.pending().cloned().expect("an opening offer");
        assert_eq!(pending.player, 0);
        assert!(
            crate::round_boundary::opening_offer(&pending).is_some(),
            "only round-opening offers are declined here: {:?}",
            pending.kind
        );
        game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::to_value(RoundBoundaryResolution::Decline).unwrap(),
        })
        .unwrap();
    }

    /// An unused space that cannot disturb the setup (`Lessons`, `House
    /// Redevelopment` and `Fencing` are never filler targets).
    fn filler(legal: &[crate::model::Space]) -> crate::model::Space {
        use crate::model::Space;
        [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
            Space::DayLaborer,
            Space::GrainSeeds,
        ]
        .into_iter()
        .find(|space| legal.contains(space))
        .expect("a filler space is legal")
    }

    /// Plays one ordinary round. The human seat takes `want` when that space is
    /// legal this round (round cards reveal some spaces only later), otherwise
    /// both seats fill their placements with unused spaces. A round-opening
    /// choice is kept live and declined, as an ordinary player may.
    fn play_round(game: &mut Game, want: Option<(crate::model::Space, Detail)>) {
        let mut want = want;
        let mut placements = 0;
        while placements < 4 {
            if game.pending().is_some() {
                decline_opening(game);
                continue;
            }
            let legal = game.legal_spaces();
            let action = match game.public.active_player {
                0 => match want.take().filter(|(space, _)| legal.contains(space)) {
                    Some((space, detail)) => crate::engine::Action { space, detail },
                    None => crate::engine::Action {
                        space: filler(&legal),
                        detail: Detail::None,
                    },
                },
                _ => crate::engine::Action {
                    space: filler(&legal),
                    detail: Detail::None,
                },
            };
            // Keep round-opening choices live instead of letting the headless
            // default answer them behind the owner's back.
            game.apply_with_decisions(action).unwrap();
            placements += 1;
        }
    }

    /// The P1 regression: the stone house comes from the ordinary renovation
    /// space, E088 from the ordinary Lessons play, and the round opening then
    /// offers several exact layouts of the same tier. Each chosen layout builds
    /// exactly itself, an illegal answer and a decline change nothing, and a
    /// saved game replays the same build.
    #[test]
    fn e088_round_opening_after_a_real_stone_renovation_builds_the_owners_layout() {
        use crate::model::{Config, House, Space};
        let cards = crate::cards::card_set_for_game(2, true);
        // `from_hands` requires exactly seven occupations and seven minor
        // improvements per seat, so seat 0's hand is E088 plus six more.
        let mut hands = vec![vec![CARD.to_owned()], Vec::new()];
        for kind in [
            crate::cards::CardKind::Occupation,
            crate::cards::CardKind::MinorImprovement,
        ] {
            let mut choices = cards
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for (seat, hand) in hands.iter_mut().enumerate() {
                hand.extend(
                    choices
                        .by_ref()
                        .take(
                            7 - usize::from(
                                seat == 0 && kind == crate::cards::CardKind::Occupation,
                            ),
                        )
                        .map(|card| card.id.clone()),
                );
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            cards,
            hands,
            0,
        )
        .unwrap();
        for player in &mut game.public.players {
            player.supply.wood = 16;
            player.supply.clay = 8;
            player.supply.stone = 8;
            player.supply.reed = 8;
            player.supply.food = 20;
        }
        // Ordinary actions only: the occupation through Lessons, wood -> clay
        // -> stone through House Redevelopment (a stage-2 round card, so the
        // driver waits until the space is revealed), then one ordinary pasture
        // so the opening has several 3-segment layouts to choose from.
        for round in 1u8..=13 {
            let owner = &game.public.players[0];
            let want = if !owner.played_cards.iter().any(|card| card == CARD) {
                let detail = Detail::PlayOccupation {
                    card_id: CARD.to_owned(),
                };
                Some((Space::Lessons, detail))
            } else if owner.house == House::Wood || owner.house == House::Clay {
                let detail = Detail::Renovate {
                    bonus_improvement: None,
                    instant_bake: 0,
                    pastures: vec![],
                };
                Some((Space::HouseRedevelopment, detail))
            } else if owner.fences.is_empty() {
                // Two adjacent cells: a one-cell pasture fenced on all four
                // sides could only grow by three or five segments, which would
                // leave the four-fence tier without a legal layout.
                let detail = Detail::Fence {
                    pastures: vec![vec![7, 8]],
                };
                Some((Space::Fencing, detail))
            } else {
                None
            };
            let Some(want) = want else {
                break;
            };
            assert_eq!(game.public.round, round, "one setup round per iteration");
            play_round(&mut game, Some(want));
        }
        let owner = game.public.players[0].clone();
        assert!(owner.played_cards.iter().any(|card| card == CARD));
        assert_eq!(owner.house, House::Stone);
        assert!(!owner.fences.is_empty(), "the ordinary pasture is fenced");
        let opening = game
            .pending()
            .cloned()
            .expect("the round after the ordinary pasture opens with E088");
        assert_eq!(opening.player, 0);
        let offer = crate::round_boundary::opening_offer(&opening).expect("E088 offer");
        let RoundBoundaryOfferKind::FenceMaster { options } = offer.kind else {
            panic!("E088 offer is a fence-master offer");
        };
        let (wood, fences) = *options
            .iter()
            .find(|(wood, fences)| layouts(&owner, *wood, *fences).len() > 1)
            .expect("a tier with several exact layouts");
        let found = layouts(&owner, wood, fences);
        assert!(found.len() > 1);
        let hash_before = game.state_hash();

        // Each legal layout builds exactly its own regions and pays the tier.
        let mut built = Vec::new();
        for layout in found.iter().take(4) {
            // The pause is cloned rather than reloaded: this game's starting
            // resources are injected out of band, so its log is deliberately
            // not replayable. The save round trip at an E088 opening is covered
            // by the web regression.
            let mut branch = game.clone();
            branch
                .resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
                    payload: serde_json::to_value(RoundBoundaryResolution::BuildFences {
                        wood,
                        detail: Some(layout.detail()),
                    })
                    .unwrap(),
                })
                .unwrap();
            let player = &branch.public.players[0];
            let mut expected = owner.fences.clone();
            for cells in &layout.regions {
                expected.extend(crate::model::pasture_border(cells));
            }
            assert_eq!(player.fences, expected, "the owner's regions are fenced");
            assert_eq!(player.supply.wood, owner.supply.wood - wood);
            assert!(branch.pending().is_none());
            built.push(player.fences.clone());
        }
        assert!(
            built.windows(2).any(|pair| pair[0] != pair[1]),
            "distinct layouts produce distinct farms"
        );

        // An answer whose layout does not match the printed tier is refused.
        let other_tier = options
            .iter()
            .find(|(other_wood, other_fences)| {
                *other_fences != fences && !layouts(&owner, *other_wood, *other_fences).is_empty()
            })
            .expect("the other printed tier is legal too");
        let wrong = layouts(&owner, other_tier.0, other_tier.1);
        let mut illegal = game.clone();
        let refused =
            illegal.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
                payload: serde_json::to_value(RoundBoundaryResolution::BuildFences {
                    wood,
                    detail: Some(wrong[0].detail()),
                })
                .unwrap(),
            });
        assert!(refused.is_err());
        assert_eq!(illegal.state_hash(), hash_before);

        // Declining the printed "may" changes nothing.
        let mut declined = game.clone();
        declined
            .resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
                payload: serde_json::to_value(RoundBoundaryResolution::Decline).unwrap(),
            })
            .unwrap();
        let player = &declined.public.players[0];
        assert_eq!(player.fences, owner.fences);
        assert_eq!(player.supply.wood, owner.supply.wood);
        assert!(declined.pending().is_none());

        // Settlement from the same pause is deterministic and reaches the same
        // farm as the first branch above.
        let answer = crate::pending::PendingResolution::Custom {
            payload: serde_json::to_value(RoundBoundaryResolution::BuildFences {
                wood,
                detail: Some(found[0].detail()),
            })
            .unwrap(),
        };
        let mut again = game.clone();
        again.resolve_pending_and_resume(answer).unwrap();
        let player = &again.public.players[0];
        assert_eq!(
            player.fences, built[0],
            "the same pause settles the same way"
        );
        assert_eq!(player.house, House::Stone);
        assert!(again.pending().is_none());
    }

    #[test]
    fn e088_only_a_stone_house_can_build() {
        for house in [House::Wood, House::Clay] {
            let mut player = owner();
            player.house = house;
            assert!(layouts(&player, 2, 3).is_empty());
            let before = player.fences.clone();
            let mut resolved = player.clone();
            assert!(resolve(
                &mut resolved,
                3,
                &TIERS,
                RoundBoundaryResolution::BuildFences {
                    wood: 2,
                    detail: None,
                },
            )
            .is_err());
            assert_eq!(resolved.fences, before);
        }
    }
}
