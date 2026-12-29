"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, definitionMap, makeSet, findSeed, finishHarvest} = require("./optional-choice-helpers.cjs");

// C073 海藻肥料 (Seaweed Fertilizer): "制約のない「種をまく」アクションを行う
// たび、その後に共通のストックから小麦1を得る。ラウンド11以降は代わりに
// 野菜1を得ることができる。" From round 11 on, taking 1 vegetable instead of
// the grain is the owner's choice (spec effects[1] optional = true). The
// browser currently grants the vegetable automatically from round 11.
test("C073: sowing from round 11 offers the optional grain-or-vegetable choice", {
  timeout: 120000,
  todo: "C073 の AfterSowGainWithRoundAlternative はラウンド11以降の種まきで確認なしに自動で野菜1を付与し（小麦ではなく野菜+1）、『代わりに野菜1を得ることができる』の任意選択を Web に出さない",
}, async t => {
  const {page, errors} = await openBrowser(t);
  const {api, uiPost, openSpace, reload} = client(page);
  const defs = await definitionMap(page);
  const setup = {
    id: "SETUP_C073", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "food", amount: 30}}, {OnPlayGain: {good: "grain", amount: 5}}],
  };
  const cardSet = makeSet([defs.C073, setup], 2);
  await findSeed(api, 2, cardSet, ["C073", "SETUP_C073"]);
  await reload();

  await openSpace("lessons");
  await page.locator("#occupation").selectOption("SETUP_C073");
  let played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  let view = played.view;
  if (!view.legal.includes("meeting_place")) {
    const space = ["day_laborer", "fishing", "forest"].find(id => view.legal.includes(id));
    view = await api("/api/play", {space, detail: "None"});
  }
  await reload();
  await openSpace("meeting_place");
  await page.locator("#minor").selectOption("C073");
  played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.ok(played.view.public.players[0].played_cards.includes("C073"));
  view = played.view;

  let fieldCell = null;
  for (let guard = 0; guard < 400; guard++) {
    if (view.decision) throw new Error(`unexpected decision ${JSON.stringify(view.decision)}`);
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    assert.equal(view.public.finished, false, "game finished before round 11");
    if (view.public.round >= 11 && view.legal.includes("grain_utilization") && fieldCell !== null) {
      break;
    }
    if (fieldCell === null && view.public.round >= 2 && view.legal.includes("farmland")) {
      fieldCell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
      view = await api("/api/play", {space: "farmland", detail: {Plow: {cell: fieldCell}}});
      continue;
    }
    const space = ["day_laborer", "fishing", "forest", "clay_pit", "reed_bank", "meeting_place", "copse", "grove", "hollow", "sheep_market", "lessons"]
      .find(id => view.legal.includes(id) && id !== "grain_seeds" && id !== "farmland" && id !== "grain_utilization");
    assert.ok(space, `no safe action at round ${view.public.round}: ${view.legal}`);
    view = await api("/api/play", {space, detail: "None"});
  }
  assert.ok(view.public.round >= 11, "reached round 11");
  assert.notEqual(fieldCell, null, "a field is ready to sow");
  const before = view.public.players[0].supply;

  await reload();
  const sown = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [{cell: fieldCell, crop: "grain"}], baking: []}},
  });
  const after = sown.public.players[0].supply;
  assert.ok(
    sown.decision,
    `C073 の任意選択（小麦1か野菜1）が Web に表示されない: round ${sown.public.round} 種まき後 supply ${JSON.stringify(before)} -> ${JSON.stringify(after)}, decision=${JSON.stringify(sown.decision)}`,
  );
  assert.deepEqual(errors, []);
});
