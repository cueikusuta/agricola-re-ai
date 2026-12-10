"use strict";
// No browser required: check the real inline card-effect renderer against
// Rust #[serde(rename_all = "snake_case")] payload representations.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

const html = fs.readFileSync(path.join(__dirname, "..", "web", "index.html"), "utf8");
const start = html.indexOf("<script>");
const stop = html.indexOf("</script>", start);
assert.ok(start >= 0 && stop > start, "missing inline browser code");
const inline = html.slice(start + "<script>".length, stop);
const cut = inline.indexOf("let state=null");
assert.ok(cut > 0, "unexpected UI entrypoint layout");
const context = vm.createContext({});
vm.runInContext(inline.slice(0, cut), context);
const label = effect => vm.runInContext(
  "cardEffectLabel(" + JSON.stringify(effect) + ")",
  context
);

assert.equal(
  label({ Prerequisite: { rule: { minimum_occupations: 2 } } }),
  "使用条件：職業2枚以上"
);
assert.equal(
  label({ Prerequisite: { rule: { minimum_animals: { animal: "sheep", number: 2 } } } }),
  "使用条件：2頭以上の羊"
);
assert.equal(
  label({ EndGameBonus: { rule: "pasture_area" } }),
  "終了時の追加得点：牧場面積"
);
assert.equal(
  label({ EndGameBonus: { rule: "spare_pasture_capacity" } }),
  "終了時の追加得点：牧場の空き容量"
);
assert.equal(
  label({ Passive: { rule: { pasture_capacity: 3 } } }),
  "継続効果：牧場の収容数＋3"
);
assert.equal(
  label({ Passive: { rule: { housing_space: 1 } } }),
  "継続効果：居住人数＋1"
);
assert.equal(
  label({ Passive: { rule: "major_stone_discount_by_rooms" } }),
  "継続効果：大進歩の石材を割引"
);
// D023 開拓者の魂: the played card opens an action space only its owner may use.
assert.equal(
  label({ Passive: { rule: "pioneering_spirit_action_space" } }),
  "継続効果：所有者だけが使えるアクションスペース"
);
assert.equal(
  label({ OnPlayGain: { good: "wood", amount: 2 } }),
  "使用時：木2個"
);
assert.equal(
  label({ Prerequisite: { rule: { animal_count_less: { animal: "sheep", number: 7 } } } }),
  "使用条件：7頭未満の羊"
);
assert.equal(
  label({ AfterAnimalAcquisitionBonusPoints: { animal: "boar", threshold: 5, points: 3, food: 0 } }),
  "家畜取得後：猪5頭以上で3点"
);
assert.equal(
  label({ AfterAnimalAcquisitionBonusPoints: { animal: "sheep", threshold: 7, points: 3, food: 2 } }),
  "家畜取得後：羊7頭以上で3点・食料2個"
);
// C019 / C049 / C041: the three effect variants this PR adds must render as
// real Japanese summaries instead of the generic "効果あり" fallback, using
// the same snake_case payload shapes serde emits for them.
assert.equal(
  label({ CardFieldTiles: { tiles: 4 } }),
  "使用時：畑タイル4枚をこのカードに置く"
);
assert.equal(
  label({ AfterWorkerPlowCardTiles: { spaces: ["farmland"], max_per_use: 2 } }),
  "畑使用後：カード上のタイルから最大2枚を耕す（任意）"
);
assert.equal(
  label({ HarvestFeedingGrainPerEmptyStable: { grain: 1, food_per_stable: 5 } }),
  "収穫の給餌：柵の外の空き厩1つにつき麦1→食料5（任意）"
);
assert.equal(
  label({ AfterFeedingOptionalExchange: {
    give: [["food", 1]],
    receive_options: [["wood", "clay"], ["vegetable"]],
  } }),
  "給餌後に食料1で資源2種または野菜1と交換（任意）"
);
console.log("Japanese card effect labels: all 16 serialization cases passed");
