# `needs_resolution` source check: B015, B026, B027, B032

- Checked: 2026-12-08
- Scope: the four non-overlapping target cards from the 20-card source review; no engine implementation.
- Source policy: BGA Wiki card pages are third-party secondary sources, not official Lookout rulings. The reviewed English card-list page is from the same site and is not an independent source. No official card-specific errata or ruling was established here.
- Checked individual pages: [B015 Carpenter's Bench](https://agricola.cloudfree.jp/?p=3242), [B026 Agrarian Fences](https://agricola.cloudfree.jp/?p=3231), [B027 Toolbox](https://agricola.cloudfree.jp/?p=3230), [B032 Kettle](https://agricola.cloudfree.jp/?p=3225); English cross-reference: [BGA Agricola Card List](https://agricola.cloudfree.jp/cardlist_en/). These are third-party secondary sources, not independent corroboration.
- General-cost authority for B027: [Lookout Games' 2016 revised rules, “Major Improvements”](https://www.lookout-spiele.de/upload/de_agricolare.html_Rules_Agricola-RE_EN.pdf) says to pay the building resources shown on an improvement. This confirms normal cost only; no official card-specific ruling was established.

## Source-confirmed card behavior and retained gaps

| Card | Confirmed by the checked card page | Specification update | Still unresolved |
|---|---|---|---|
| B015 | Immediately after using a wood accumulation space, optionally build exactly one pasture using only wood gained from that space; one fence section is free. The checked page does not list a wooden-room discount. | Removed the erroneous persistent wooden-room discount; described the post-space trigger and the free fence section. Test contract now checks the resource source and free section. | Engine/vocabulary contract for exactly one pasture paid only from the just-gained wood, with one fence section free. This is an engine/data-model gap, not an unsettled source reading. |
| B026 | When using Grain Utilization, may replace one of its two normal actions with Build Fences. The other normal action remains usable. | Represented with the proposed `replace_action` operation and separated test cases for replacing Sow or Bake Bread. | Exact action-choice window/trigger and engine implementation for substitution. |
| B027 | During the work phase, after each turn building one or more rooms, stables, or fences, may build one of Joinery, Pottery, or Basketmaker's Workshop. The page says the improvement is built, with no free-cost wording; normal improvement cost therefore remains due. | Represented as `on_turn_end` with a raw qualifying-turn condition and the existing `build_improvement` kind/options. Added a test that multiple qualifying buildings in a turn grant only one build. | Formal predicate aggregating qualifying builds within the completed turn; engine post-turn major-improvement action window and normal-cost payment. No card-text ambiguity identified in this pass. |
| B032 | At any time, choose one of exactly three rates: 1 grain -> 3 food; 3 grain -> 4 food + 1 point; or 5 grain -> 5 food + 2 points. | Changed to the documented `anytime` trigger and proposed `multi_rate_exchange` rates; added a no-intermediate-rate contract test. | Anytime legal windows/replay contract and tiered-exchange engine implementation. No card-text ambiguity identified in this pass. |

## Scope exclusions

The other 16 requested cards were not changed because their actual files are already in open work scopes: B004, B034, C003, C020, C051, C053, C054, C056 in PR #661; B024 in PR #716; B029 and B035 in PR #726; B030 in PR #671; C025 and C039 in PR #599; C044 and C060 in PR #662; C056 is also named in Issue #583. B015/B026/B027/B032 are not present in the inspected file lists for PRs #599, #661, #662, #671, #716, #726, #811, or #812. Shared `docs/rule-decisions.md` and `PROGRESS.md` were left unchanged because active PR/agent work touches them.

## Verification boundary

The source review confirms the descriptions above against the cited third-party BGA Wiki pages. It does not establish official Lookout rulings, nor implement any of the remaining vocabulary/engine contracts. The card-spec validation is reported separately in the PR checks.
