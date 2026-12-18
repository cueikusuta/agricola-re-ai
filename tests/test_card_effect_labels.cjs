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
assert.equal(
  label({ OnPlayGainIfPlayerCount: { players: 3, good: "reed", amount: 1 } }),
  "3人対戦で出したとき：葦1個"
);
assert.equal(
  label({ AfterOtherPlayerRenovationGain: { good: "reed", amount: 1 } }),
  "ほかのプレイヤーが改築するたび：葦1個"
);
context.state = {card_definitions: [
  {id:"D056", cost:[["wood",1]], points:0, effects:[]},
  {id:"A037", cost:[["wood",1]], points:0, effects:[]}
]};
assert.equal(vm.runInContext('cardLabel("D056")', context), "屠畜場（D056）");
assert.equal(
  vm.runInContext('cardSummary("D056")', context),
  "費用：木1 / 0点 / 調理用の進歩で羊か猪を食料に換えると、1頭につき食料1を追加で得る"
);
assert.match(vm.runInContext('cardSummary("A037")', context), /追加効果なし$/);
console.log("Japanese card effect labels: serialization and D056 card summary passed");
