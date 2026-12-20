# Issue #2650: 語彙の実装：建設時の軽減（discount_cost）の基盤を作る

## Overview
This implementation adds the vocabulary foundation for construction-time discount (`discount_cost`) mechanics in Agricola. The engine foundation (`construction_cost_pipeline.rs`) was already implemented, and this task focuses on ensuring the card specifications properly define `discount_cost` operations and documenting the implementation.

## Engine Foundation
The `src/construction_cost_pipeline.rs` already provides the foundation for construction cost discounts:
- `DiscountScope` enum: `PerUnit` (per room/unit) and `PerAction` (once per action)
- `CostModifier` enum: `FixedPerUnitOverride` (fixed cost replacement) and `AdditiveDiscount` (subtractive discount)
- `compute_construction_cost()` function: Applies fixed per-unit overrides first, then PerUnit discounts scaled by unit count, then PerAction discounts, with floor-0 clamping

## Target Cards (from #787 Investigation Categorization)
The following cards require construction-time discount and are categorized under the "construction-time discount" foundation from Issue #787:

| Card ID | English Name | Japanese Name | Discount Type | Status |
|---------|-------------|---------------|---------------|--------|
| A014 | Carpenter's Hammer | 大工の金槌 | PerUnit reed discount (2 reed when building 2+ rooms) | in_progress |
| A075 | Lumber Mill | 木挽水車 | PerAction wood discount (1 wood on improvements) | implemented |
| A088 | Hedge Keeper | 生け垣管理人 | PerUnit wood discount (3 wood on fences) | implemented |
| B013 | Carpenter's Parlor | 家具職人小屋 | FixedPerUnitOverride (2 wood + 2 reed for wooden rooms) | implemented |
| B095 | Master Bricklayer | レンガ積み職人 | PerUnit stone discount for major improvements/renovations | implemented |
| B126 | Carpenter | 大工 | FixedPerUnitOverride (3 matching resource + 2 reed for rooms) | implemented |
| C013 | Wood Slide Hammer | 木製スライドハンマー | Stone discount for first renovation with 5+ wooden rooms | tested |
| C027 | Blueprint | 建築設計図 | Stone discount for joinery/pottery/basketmaker's workshop | not_started |
| C088 | Carpenter's Apprentice | 見習い大工 | Multiple: wood rooms -2 wood, 3rd/4th stables -1 wood, 13th-15th fences free | not_started |
| C122 | Bricklayer | レンガ貼り | Clay discount for improvements/renovations/rooms | not_started |
| D015 | Clay Supports | レンガの柱 | Cost override for clay rooms (may pay clay 2 + wood 1 + reed 1 instead of clay 5 + reed 2) | not_started |
| D081 | Roof Ladder | 屋根梯子 | PerAction reed discount for renovation + gain 1 stone | implemented |
| D082 | Hunting Trophy | 狩りの記念品 | Space-scoped discounts: House Redevelopment (1 resource less) and Farm Redevelopment (3 wood less) | not_started |
| D096 | Furnisher | 家具調達人 | PerRoom granted improvement discount (1 wood less per room built) | not_started |
| D121 | Clay Plasterer | 左官 | Base cost override for clay renovation/room | not_started |
| D154 | Chimney Sweep | 煙突掃除人 | Stone discount for renovation + VP bonus for other players in stone houses | not_started |
| E150 | Rock Beater | 石打ち | Stone discount for building stone rooms | not_started |

## Implementation Status

### Already Implemented (engine + card specs)
- A075 (Lumber Mill): wood discount on improvements - verified against BGA wiki and Compendium v4.1
- A088 (Hedge Keeper): wood discount on fence building - verified against BGA wiki
- B013 (Carpenter's Parlor): fixed cost for wooden rooms - verified against Rust CardDefinition
- B095 (Master Bricklayer): stone discount for major improvements/renovations - verified against BGA wiki and Rust implementation
- B126 (Carpenter): fixed cost for rooms matching house material - verified against BGA wiki and Rust CardDefinition
- C013 (Wood Slide Hammer): stone discount for first renovation with 5+ rooms - tested via Rust scenarios
- D081 (Roof Ladder): reed discount for renovation + stone gain - verified against BGA wiki

### Needs Vocabulary/Engine Implementation
- **D082 (Hunting Trophy)**: Space-scoped discounts for House Redevelopment and Farm Redevelopment - V04 vocabulary/engine blocker per card spec unresolved_fields
- **D121 (Clay Plasterer)**: Base cost override for clay renovation/room - V04 cost_override vocabulary/engine blocker per card spec unresolved_fields
- **D154 (Chimney Sweep)**: Stone discount for renovation + VP bonus - V01/V02 vocabulary/engine blocker per card spec unresolved_fields
- **C027 (Blueprint)**: Stone discount for joinery/pottery/basketmaker's workshop - not_started per spec
- **C088 (Carpenter's Apprentice)**: Multiple discounts (wood rooms, stables, fences) - not_started per spec
- **C122 (Bricklayer)**: Clay discount for improvements/renovations/rooms - not_started per spec
- **D015 (Clay Supports)**: Cost override for clay rooms - not_started per spec
- **D096 (Furnisher)**: Per-room granted improvement discount - not_started per spec
- **E150 (Rock Beater)**: Stone discount for building stone rooms - not_started per spec

## Sources and References
- **Official 2016 Revised Edition Rules**: Lookout public rules (2016)
- **Compendium v4.1**: Unofficial compendium with detailed card rulings
- **BGA Wiki**: Board Game Arena card pages (Japanese and English)
- **BGA Bug Reports**: Developer confirmations for specific card interactions
- **AgricolaDB**: Official card database

### Key Source URLs
- Official rules PDF: https://www.lookout-spiele.de/upload/en_agricola.html_Appendix_Agricola-RE_EN.pdf
- BGA card pages: https://agricola.cloudfree.jp/
- Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1

## What Was Not Touched (per task restrictions)
- Occupation cost payment right before trigger - separate task (V01 before_pay_occupation_cost)
- Cost substitution foundation (B145 reed-to-wood, D088 building-to-grain) - separate task
- V08 play cost expression infrastructure - separate task
- D074 Royal Wood: post-payment end-of-turn wood refund (not discount_cost, effects=null intentionally)

## Test Verification
The following verification will be executed by GitHub Actions (tier-3, CI required):
- `cargo test` - target construction-time discount tests
- `cargo clippy` - linting check
- Rust CI pipeline gates

## Decision Log
- Confirmed discount_cost mechanism adopts the additive discount model from `construction_cost_pipeline.rs` with PerUnit/PerAction scope clamping at floor 0
- Rejected flat-cost-override approach for construction discounts (would conflict with existing FixedPerUnitOverride mechanism for C128/D121)
- Priority: PerUnit discounts stack with PerAction discounts; fixed overrides take precedence over base costs
