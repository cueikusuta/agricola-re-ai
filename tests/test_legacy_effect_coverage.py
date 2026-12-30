"""#2123: legacy 投影経路が扱わない ``CardEffect`` を明示確認する静的ガード。

カード効果の実装は2本道になっている。

- **dispatcher 経路**（``src/card_events/**``）: 全バリアントを exhaustive match で
  処理するため、新規追加はコンパイルエラーで更新漏れを検出できる。
- **legacy 投影経路**（``src/cards/mod.rs::apply_on_play_with_receipts`` と
  ``src/card_events/legacy.rs``）: AI のカード選好・アクション投影から本番でも
  使われるが、明示的に列挙したバリアントだけを処理し、残りは catch-all で無視する。

結果として新しい ``CardEffect`` を追加しても legacy 投影側は**警告なしに効果が落ちる**。
本テストは「全バリアント − legacy 投影側が参照するバリアント ⊆ チェックイン済み
allowlist」を強制し、新規バリアントを追加したら legacy 側の扱いを明示（実装する、
または allowlist に足して意図的に未対象とする）せざるを得なくする。

挙動は一切変えない: ``src/**`` は読み取りのみ。allowlist は現状の差集合の初期値。

Scope（#2123 の指定どおり）:

- 未対象バリアントの列挙元は ``apply_on_play_with_receipts`` と ``legacy.rs`` の
  2つだけ。コスト・前提判定を担当する ``play_in_context`` / ``can_play_in_context`` /
  ``apply_player_count_play_gains`` は範囲外（これらが扱う variant は allowlist 側に
  残る）。
- ``legacy.rs`` は ``#[cfg(test)]`` の等価テスト用だが、差分の把握のため範囲に含める。
"""

from __future__ import annotations

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CARD_EFFECT_SOURCE = ROOT / "src" / "cards" / "mod.rs"
LEGACY_SOURCE = ROOT / "src" / "card_events" / "legacy.rs"

# 現状の差集合（全バリアント 374 件 − legacy 投影側が参照 113 件 = 261 件）を
# そのまま初期値としてチェックインする。新規バリアント追加時は、このリストに
# 追記する前に「legacy 投影側で本当に無視してよいか」を必ず確認すること。
UNHANDLED_ALLOWLIST = frozenset(
    {
    # E085 is triggered by cooking boar or cattle and checks room capacity
    # against the live board; none of these happen when a card is played.
    "CheckCardBecomesRoom",
    "ConvertAnimalToFoodBoar",
    "ConvertAnimalToFoodCattle",
    # E142 executes an explicit feeding exchange in the harvest engine.
    "HarvestFeedingExchange",
    "AdditionalPlayCostInRounds", "AfterAnimalAcquisitionBonusPoints", "AfterAnimalMarketOptionalBuySameAnimal", "AfterAnyImprovementPlaceOnCard", "AfterAnyWoodRoomBuildGain", "AfterAnyWorkerBonusPoints", "AfterAnyWorkerGain",
    "AfterAnyWorkerGainByCountIfNotActor", "AfterAnyWorkerOthersGain", "AfterAnyWorkerPigMarketGain", "AfterAnyWorkerPigMarketGainAnimal", "AfterAnyWorkerPlaceOnCard", "AfterAnyWorkerQuarryGain", "AfterAnyWorkerWoodlandPairGain", "AfterBakeBreadGainIfAnimal",
    "AfterBakeBreadOptionalExchange", "AfterBuildRoomOptionalFamilyGrowth", "AfterCardPlayGainFromCard", "AfterClayConstructionGain", "AfterClaySpacePlaceClayToPlow", "AfterFenceBuildExchange",
    "AfterFenceBuildStable", "AfterFenceNewPastureGain", "AfterFencePlaceSheepOnLargePasture", "AfterFireplaceUpgradeGain", "AfterGrainUtilizationPlaceFoodForBonusPoint", "AfterHarvestBakeGain",
    "AfterHarvestChooseGainIfAtLeast", "AfterHarvestGain", "AfterHarvestGainIfAtLeast", "AfterHarvestGainPointsIfHouse", "AfterHarvestOptionalExchange", "AfterHarvestPlaceOnCard",
    # B082 is a resumable harvest-end decision, not a legacy on-play projection.
    "AfterHarvestOptionalPurchase",
    "AfterImprovementChooseGain", "AfterImprovementGain", "AfterImprovementGainAnimalIfMajor", "AfterImprovementPlayedGain", "AfterMajorImprovementPlaceOnCard", "AfterMajorImprovementPlaceOnRoundSpaces",
    "AfterOccupationBuildStableAtCounts", "AfterOccupationGain", "AfterOccupationGainPerFoodCost", "AfterOccupationPlayOptionalPayForFoodPerOccupation", "AfterOccupationPlayOrderReward", "AfterOtherPlayerFifthPersonGain",
    "AfterOtherPlayerRenovationGain", "AfterOtherPlayerWorkerGain", "AfterOwnFamilyGrowthGain", "AfterPlacementGainIfImprovementsEqualOccupations", "AfterReedBankExchangeReedForVegetable", "AfterRenovationBuildStable", "AfterRenovationOptionalExchange",
    "AfterRenovationGain", "AfterRenovationGainFoodAndPointsIfRoundInRange", "AfterRenovationInRounds", "AfterRenovationPlaceOnRoundSpaces", "AfterRenovationPlaceOnRoundSpacesRepeating", "AfterRenovationRestockCard",
    "AfterRoomBuildGain", "AfterRoomBuildDiscountedImprovementAction", "AfterRoomBuildPerRoomFoodPoints", "AfterRoomBuildPlaceOnCard", "AfterRoomBuildPlaceOnRoundSpaces", "AfterSowExtraCropOnPastureAdjacent", "AfterSowGain",
    "AfterSowGainIfSownAtLeast", "AfterSowGainIfVegetableSown", "AfterSowGainPerDistinctCrop", "AfterSowGainPerDistinctCropIncludingGrants", "AfterSowGainPerStable", "AfterSowGainPerVegetableField", "AfterSowGainWithRoundAlternative",
    "AfterStableBuiltGainFood", "AfterStableOrdinalGain", "AfterTurnMultipleStablesGainAnimal", "AfterWorkPhaseGainIfResourceGreaterThan", "AfterWorkerAccumulationAtMostGrantImprovementAction", "AfterWorkerAccumulationCountGain", "AfterWorkerAccumulationPairBuyPoints",
    "AfterWorkerAnimalMarketAdjacentGain", "AfterWorkerBonusPoints", "AfterWorkerBuildRoomAndStableGainAnimalByHouse", "AfterWorkerChoiceGain", "AfterWorkerGain", "AfterWorkerGainAnimal",
    "AfterWorkerGainAnimalIfHomeEmpty", "AfterWorkerGainBundle", "AfterWorkerGainByOtherAccumulation", "AfterWorkerGainFromCard", "AfterWorkerGainIfAnimalAccumulationAtLeast", "AfterWorkerGainIfFencesAtLeastRound",
    "AfterWorkerGainIfOwnsAnimal", "AfterWorkerGainIfPreHarvestRevealedCard", "AfterWorkerGainIfRevealedInRounds", "AfterWorkerGainIfSameGoodAccumulationUsed", "AfterWorkerGainIfStockAtMost", "AfterWorkerGainIfUsed",
    "AfterWorkerGainInRounds", "AfterWorkerGainOtherAccumulationFood", "AfterWorkerGainPerAnimal", "AfterWorkerGainPerBakingImprovement", "AfterWorkerGainPerMarketAnimal", "AfterWorkerGainPerNewAnimal",
    "AfterWorkerOptionalBundleGain", "AfterWorkerOptionalBuyAnimalFromTable", "AfterWorkerOptionalBuyBuildingResource", "AfterWorkerOptionalBuySpecificAnimal", "AfterWorkerOptionalExchange", "AfterWorkerOptionalFamilyGrowthForPenalty",
    "AfterWorkerOptionalMultiExchange", "AfterWorkerOptionalPayForFoodPerPersonAndGood", "AfterWorkerOptionalPayGoodGainAnimal", "AfterWorkerOptionalTakeOtherAccumulation", "AfterWorkerOrdinalAccumulationGain", "AfterWorkerPayToScheduleFood",
    "AfterWorkerPlaceOnCard", "AfterWorkerPlowExtraFromCard", "AfterWorkerRoundGatedGain", "AfterWorkerScheduleFood", "AfterWorkerSpacePlayOccupationIfLessonsOccupied", "AfterWorkerSpaceBakeBread", "AfterWorkerSpaceBuildRooms",
    # C025 is an after-worker-space bake grant like A024 above; the legacy
    # on-play projection has no worker-placement state to trigger it.
    "AfterLastAccumulationSpaceBakeBread",
    "AfterWorkerSpaceBuildStable", "AfterWorkerSpaceFamilyGrowth", "AfterWorkerSpaceIfOtherSpaceAccumulationGain", "AfterWorkerSpaceImprovementAction", "AfterWorkerSpaceOptionalImprovementAction", "AfterWorkerSpacePayFoodRepeatImprovementAction", "AfterWorkerSpacePlaceOnRoundSpaces", "AfterWorkerSpacePlowFields",
    "AfterWorkerSpaceSowOneField", "AfterWorkerSpendAnimalExchange", "AfterWorkerSpendPlowField", "AfterWorkerUnusedAccumulationAtLeastGain", "Anytime", "BeforeBakeBreadGainPerAccumulationWorker",
    "BeforeBakeBreadOptionalExchange", "BeforeBakeBuildMajorImprovement", "BeforeBakeGainPerAccumulationWorker", "BeforeBakeOptionalExchange", "BeforeCookingImprovementMoveFromCard", "BeforeFinalHarvestCollectAllBoardGoods", "BeforeWorkerChoiceAndGainIfMostRecentRoundCard",
    # B146 pays with a hand card after a space use; the on-play projection has neither.
    "AfterWorkerOptionalDiscardForBuildingResource",
    # B063 resolves in the live occupation-cost decision, not while projecting on-play effects.
    "BeforePayOccupationCostOptionalExchange",
    "BeforeWorkerGainIfAccumulatedWood", "BeforeWorkerGainIfMostRecentRoundCard", "BeforeWorkerGainIfRevealedInRounds", "BreedingPhaseStartGainAnimalIfUnfencedEmptyStable", "BuildFenceFreeFromCard", "CardEmptyTrigger",
    "CardThresholdTrigger", "EndGameBonus", "EndGameScoreFromCard", "EndOfWorkPhaseGainIfOwnerUsedSpaces", "EndOfWorkPhaseGainIfSpacesOccupied", "EndOfWorkPhaseGainIfFarmyardGoodPlaced",
    # E158 resolves in the work-phase-end dispatcher with a live accumulation
    # snapshot, never in the legacy on-play projection.
    "EndOfWorkPhaseGainPerAccumulationSpaceWithGood", "EndScoringGainVegetablesByCardSets",
    "ExchangeCardCounterForBoarOnCard", "FeedingPhaseGainFromCard", "FeedingPhaseGainPerCardCounter", "FreePlayRoundOneLaborStart", "GrowFamilyNoRoom", "HarvestBreedingOptionalBuy",
    "HarvestFeedingGain",
    "HarvestFeedingGainIfHouse",
    "AllPlayerEndGameBonus", "ExchangeCardCounterForBoarOnCard", "FeedingPhaseGainFromCard", "FeedingPhaseGainPerCardCounter", "FreePlayRoundOneLaborStart", "GrowFamilyNoRoom", "HardCluster2Card", "HarvestBreedingOptionalBuy", "HarvestFeedingGain", "HarvestFeedingGainIfHouse", "HarvestFeedingOptionalExchange", "HarvestFieldBonusExchange", "HarvestFieldGainIfGrainHarvestedAtLeast", "HarvestFieldGainIfNoMinorPlayed", "HarvestFieldGainPointsIfFarmyardFull", "OnPlayUnstartedRoundsWoodAndFence",
    "HarvestFieldOptionalAddCrop", "HarvestFieldOptionalExchange", "HarvestStartBuyAnimalPerPasture", "HarvestStartGain", "HarvestStartGainAnimalByFencedStables", "HarvestStartGainIfFields",
    # A058 only resolves in the non-harvest RoundEnd dispatcher, never when the card is played.
    "NonHarvestRoundEndTakeVegetableFromFieldExchange",
    "MajorImprovementFreeFromCard", "MoveAllCardCounterToSupply", "NonHarvestRoundEndBakeBread", "NonHarvestRoundEndChooseExchange", "NonHarvestRoundEndFoodDebt", "OnAnyPlayerBuildingResourceConverterPlayed",
    "OnPlayBuildFireplace", "OnPlayCarriageTrip", "OnPlayDrawPlayOrPassOccupation", "OnPlayFurrows", "OnPlayGainByHandOccupationCount", "OnPlayGainBySpace",
    "OnPlayGainEachOtherPlayer", "OnPlayGainIfHarvestsEqualOccupations", "OnPlayGainIfOnlyOwnerWithRooms", "OnPlayGainIfPlayerCount", "OnPlayGainIfRemainingRounds", "OnPlayGainIfRound",
    "OnPlayGainInRounds", "OnPlayGainPerRemainingRound", "OnPlayGainByRemainingRounds", "OnPlayGainWoodPerAccumulationSpace", "OnPlayOccupationGainAllFromCard", "OnPlayPlaceAlternatingPayloads", "OnPlayPlaceFencesOnCard",
    "OnPlayPlaceFieldTilesOnCard", "OnPlayPlaceFoodOnChosenFutureRound", "OnPlayPlaceOnCard", "OnPlayPlaceOnRoundSpaces", "OnPlayPlowUpTo", "OnPlayReturnStablesForGood",
    "OnPlayScheduleNonWoodHouse", "OnPlaySiteManagerPurchase", "OpenAirFarmer", "OtherPlayerInterruptCard", "OtherPlayerReactionCard", "PendingProbe",
    "PlaceClayOnUnusedFarmyard", "PlayCostPerFamilyMember", "PlowField", "Prerequisite", "ReplantLastCropAfterHarvest", "ReturningHomeCopyEffect", "ReturningHomeGainIf",
    # D150/D094 fire in the live engine after the worker placement; the
    # legacy on-play projection has no round-placement state, so they stay
    # unhandled by design.
    "ReturnFirstPersonOnSecondFamilyGrowth",
    "ReturnFirstPersonOnSecondBuildRoom",
    "ReturningHomeGainPointsPerNewbornFromSpace", "RoundEndGainIfBoardWoodEmpty",
    "SkipNextHarvest", "SowYieldDelta", "SpecialBreed", "StableFertilizerExtraHarvest", "StartRoundBuildStableIfStoneHouse", "StartRoundBuyCropsIfHarvestRound",
    "StartRoundBuyGoodForFamilyFood", "StartRoundCardChoice", "StartRoundChooseExchange", "StartRoundCollectOwnRoundSpace", "StartRoundCopyUnusedRoundSpace", "StartRoundExchangeForFoodAndPoints",
    "StartRoundGain", "StartRoundGainFromCard", "StartRoundGainIfAccumulationAtLeast", "StartRoundGainIfAccumulationGrew", "StartRoundGainIfFamilyAndRooms", "StartRoundGainIfFoodAtLeastRound",
    "StartRoundGainAnimalPerUnoccupiedRoomByHouse", "StartRoundGainIfGoodsOnRoundSpaces", "StartRoundGainIfLessonsOccupants", "StartRoundGainIfNoHarvestAndAnimals", "StartRoundGainIfNoMinorPlayed", "StartRoundGainIfReedBedReceivedReed", "StartRoundFamilyGrowthIfStoneSpaceRevealed", "StartRoundGainIfStoneSpaceRevealed",
    "StartRoundGainIfStoneStock", "StartRoundGainInRounds", "StartRoundPlaceFoodOnNextRoundSpaces", "StartRoundPlayCardIfStoneHouse", "StartRoundPlowFieldIfHouse",
    "StockProtectorFencing", "WorkPhaseStartGain", "WorkPhaseStartGainPointsIfResources", "WorkPhaseStartOptionalExchange",
    # Returning Home is resolved by the dedicated work-phase-end dispatcher, not on-play.
    "ReturningHomePlayOccupationIfLessonsEmpty",
    "BeforeHarvestDiscardFieldGrainForBoars",
    "HarvestStartBasketCarrierPurchase",
    "PlayCost",
    "OnPlayGainByMajorImprovementsThresholds",
    }
)


def _strip_comments(source: str) -> str:
    """コメント・属性・文字列リテラルを除いたソースを返す。

    属性（``#[cfg(test)]`` など）を落とさないと、variant の直前に付いた属性の
    識別子を variant 名と誤認してしまう（実例: ``#[cfg(test)] PendingProbe``）。
    """
    out: list[str] = []
    i = 0
    n = len(source)
    while i < n:
        char = source[i]
        if char == '"':
            j = i + 1
            while j < n and source[j] != '"':
                if source[j] == "\\":
                    j += 1
                j += 1
            out.append(source[i : j + 1])
            i = j + 1
            continue
        if char == "'" and i + 2 < n and source[i + 2] == "'":
            out.append(source[i : i + 3])
            i += 3
            continue
        if char == "/" and source[i + 1 : i + 2] == "/":
            while i < n and source[i] != "\n":
                i += 1
            continue
        if char == "/" and source[i + 1 : i + 2] == "*":
            i += 2
            while i + 1 < n and not (source[i] == "*" and source[i + 1] == "/"):
                i += 1
            i += 2
            continue
        if char == "#" and source[i + 1 : i + 2] == "[":
            depth = 0
            while i < n:
                if source[i] == "[":
                    depth += 1
                elif source[i] == "]":
                    depth -= 1
                    if depth == 0:
                        i += 1
                        break
                i += 1
            continue
        out.append(char)
        i += 1
    return "".join(out)


def _enum_body(source: str) -> str:
    match = re.search(r"pub\s+enum\s+CardEffect\s*{", source)
    if match is None:
        raise AssertionError("pub enum CardEffect が src/cards/mod.rs に見つからない")
    start = match.end()
    depth = 1
    index = start
    while depth:
        char = source[index]
        if char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
        elif char == '"':
            index += 1
            while source[index] != '"':
                if source[index] == "\\":
                    index += 1
                index += 1
        elif char == "/" and source[index + 1 : index + 2] == "/":
            while source[index] != "\n":
                index += 1
            continue
        index += 1
    return source[start : index - 1]


def _function_body(source: str, header: str) -> str:
    match = re.search(header, source)
    if match is None:
        raise AssertionError(f"関数が見つからない: {header}")
    open_index = source.index("{", match.end())
    depth = 0
    index = open_index
    while True:
        char = source[index]
        if char == '"':
            index += 1
            while source[index] != '"':
                if source[index] == "\\":
                    index += 1
                index += 1
        elif char == "/" and source[index + 1 : index + 2] == "/":
            while source[index] != "\n":
                index += 1
            continue
        elif char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                return source[open_index : index + 1]
        index += 1


def card_effect_variants() -> list[str]:
    """``pub enum CardEffect`` のバリアント名を定義順に返す。"""
    source = CARD_EFFECT_SOURCE.read_text(encoding="utf-8")
    cleaned = _strip_comments(_enum_body(source))
    parts: list[str] = []
    buffer = ""
    depth = 0
    for char in cleaned:
        if char in "({[":
            depth += 1
        elif char in ")}]":
            depth -= 1
        if char == "," and depth == 0:
            parts.append(buffer)
            buffer = ""
        else:
            buffer += char
    if buffer.strip():
        parts.append(buffer)
    names: list[str] = []
    for part in parts:
        # 属性・doc は _strip_comments で既に除去済みなので先頭の識別子が variant 名。
        found = re.search(r"[A-Za-z_][A-Za-z0-9_]*", part)
        if found:
            names.append(found.group(0))
    return names


def legacy_referenced_variants() -> tuple[set[str], set[str]]:
    """legacy 投影側が参照するバリアントを (at_round, legacy.rs) で返す。"""
    cards_source = CARD_EFFECT_SOURCE.read_text(encoding="utf-8")
    at_round = _strip_comments(
        _function_body(
            cards_source,
            r"pub\(crate\)\s+fn\s+apply_on_play_with_receipts\s*\(",
        )
    )
    legacy_source = _strip_comments(LEGACY_SOURCE.read_text(encoding="utf-8"))
    pattern = re.compile(r"CardEffect::([A-Za-z_][A-Za-z0-9_]*)")
    return set(pattern.findall(at_round)), set(pattern.findall(legacy_source))


class LegacyEffectCoverageTests(unittest.TestCase):
    def test_the_enum_parses_without_duplicate_variant_names(self):
        variants = card_effect_variants()
        self.assertGreater(len(variants), 200, "enum の解析結果が少なすぎる")
        self.assertEqual(len(variants), len(set(variants)), "variant 名が重複している")
        self.assertIn("OnPlayGain", variants, "代表的 variant の解析に失敗している")

    def test_legacy_references_only_real_variants(self):
        variants = set(card_effect_variants())
        at_round, legacy = legacy_referenced_variants()
        for source_name, refs in (("apply_on_play_with_receipts", at_round),
                                  ("legacy.rs", legacy)):
            stale = sorted(refs - variants)
            self.assertEqual(
                stale, [], f"{source_name} が存在しない variant を参照している: {stale}"
            )

    def test_every_unhandled_variant_is_allowlisted(self):
        """新規 variant を追加したら、legacy 側の扱いを明示せないとここで落ちる。"""
        variants = set(card_effect_variants())
        at_round, legacy = legacy_referenced_variants()
        unhandled = sorted(variants - (at_round | legacy))
        added = [name for name in unhandled if name not in UNHANDLED_ALLOWLIST]
        self.assertEqual(
            added,
            [],
            "legacy 投影側が未対応の新規 CardEffect。"
            "apply_on_play_with_receipts / legacy.rs で扱うか、"
            "意図的に未対象なら UNHANDLED_ALLOWLIST に追記すること: "
            f"{added}",
        )

    def test_the_allowlist_has_no_stale_entries(self):
        """対応済みになった variant は allowlist から削除する（腐敗防止）。"""
        variants = set(card_effect_variants())
        at_round, legacy = legacy_referenced_variants()
        unhandled = variants - (at_round | legacy)
        stale = sorted(UNHANDLED_ALLOWLIST - unhandled)
        self.assertEqual(
            stale,
            [],
            "legacy 投影側が対応済みなのに allowlist に残っている: "
            f"{stale}",
        )

    def test_the_scoped_sources_still_exist(self):
        """範囲とした2ソースが将来の改名・削除で消えていないことを確認する。"""
        cards_source = CARD_EFFECT_SOURCE.read_text(encoding="utf-8")
        projection = _function_body(
            cards_source,
            r"pub\(crate\)\s+fn\s+apply_on_play_effects_at_round\s*\(",
        )
        self.assertIn("apply_on_play_with_receipts(", _strip_comments(projection))
        self.assertTrue(LEGACY_SOURCE.exists())
        legacy_source = LEGACY_SOURCE.read_text(encoding="utf-8")
        self.assertIn("pub fn apply_on_play_effects_legacy(", legacy_source)
        self.assertIn("pub fn harvest_field_rewards_legacy(", legacy_source)


if __name__ == "__main__":
    unittest.main()
