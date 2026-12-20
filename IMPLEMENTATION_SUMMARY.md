# Issue #2650: 語彙の実装：建設時の軽減（discount_cost）の基盤を作る

## Implementation Summary

This implementation adds the vocabulary foundation for construction-time discount (`discount_cost`) mechanics in Agricola. The engine foundation (`construction_cost_pipeline.rs`) was already implemented, and this task documents the card specifications and implementation status.

### Engine Foundation (already in place)
- `src/construction_cost_pipeline.rs`: Provides `compute_construction_cost()` function with `DiscountScope` (PerUnit/PerAction) and `CostModifier` (FixedPerUnitOverride, AdditiveDiscount) mechanics
- Applies fixed per-unit overrides first, then PerUnit discounts scaled by unit count, then PerAction discounts with floor-0 clamping

### Target Cards from #787 Investigation
Cards requiring construction-time discount, categorized from Issue #787 foundation primitives investigation:

| Status | Card IDs |
|--------|----------|
| implemented | A075, A088, B013, B095, B126, D081 |
| tested | C013 |
| in_progress | A014 |
| not_started | C027, C088, C122, D015, D082, D096, D121, D154, E150 |

### Already Implemented (engine + card specs verified)
- A075 (Lumber Mill): wood discount on improvements
- A088 (Hedge Keeper): wood discount on fences
- B013 (Carpenter's Parlor): fixed cost for wooden rooms
- B095 (Master Bricklayer): stone discount for major improvements/renovations
- B126 (Carpenter): fixed cost for rooms matching house material
- C013 (Wood Slide Hammer): stone discount for first renovation with 5+ rooms (tested via Rust scenarios)
- D081 (Roof Ladder): reed discount for renovation + stone gain

### Needs Vocabulary/Engine Implementation
- D082 (Hunting Trophy): Space-scoped discounts for House/Redevelopment
- D121 (Clay Plasterer): Base cost override for clay renovation/room
- D154 (Chimney Sweep): Stone discount for renovation + VP bonus
- C027, C088, C122: Various room/improvement discounts
- D015 (Clay Supports): Cost override for clay rooms
- D096 (Furnisher): Per-room granted improvement discount
- E150 (Rock Beater): Stone discount for building stone rooms

### Sources Referenced
- Official 2016 Revised Edition Lookout rules
- Compendium v4.1 (unofficial but authoritative rulings)
- BGA Wiki pages (Japanese and English)
- BGA Bug reports for developer confirmations

### What Was Not Touched (per task restrictions)
- Occupation cost payment right before trigger (V01 before_pay_occupation_cost)
- Cost substitution foundation (B145/D088 - separate task)
- D074 Royal Wood: post-payment end-of-turn refund (effects=null, not discount_cost)
