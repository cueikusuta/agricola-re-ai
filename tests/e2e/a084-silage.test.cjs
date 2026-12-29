"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, definitionMap, makeSet, findSeed} = require("./optional-choice-helpers.cjs");

// A084 穀物飼料 (Silage): "収穫のないラウンドの帰宅フェイズのたびに、小麦1だけ
// 払えば、家畜1種類だけ繁殖させることができる。" The payment and breeding are
// optional (spec optional = true). At a harvest-free round end the engine
// currently pays 1 grain and breeds automatically without offering a choice.
test("A084: a harvest-free round end offers the optional grain-for-breeding choice", {
  timeout: 120000,
  todo: "A084 の SpecialBreed は収穫のないラウンド終了時に小麦と繁殖可能な家畜がいると確認なしで自動支払い・繁殖（小麦-1・家畜+1）し、『小麦1だけ払えば家畜1種類だけ繁殖させることができる』の任意選択を Web に出さない",
}, async t => {
  const {page, errors} = await openBrowser(t);
  const {api, uiPost, openSpace, reload} = client(page);
  const defs = await definitionMap(page);
  const setup = {
    id: "SETUP_BREED", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayPlowField: {fields: 2, adjacent: false, vegetable_only: false}},
      {OnPlayBuildStable: {amount: 2, wood_cost: 0, scope: "any_site"}},
      {OnPlayGainAnimal: {animal: "sheep", amount: 2}},
      {OnPlayGain: {good: "grain", amount: 2}},
    ],
  };
  const cardSet = makeSet([defs.A084, setup], 2);
  await findSeed(api, 2, cardSet, ["A084", "SETUP_BREED"]);
  await reload();

  await openSpace("lessons");
  await page.locator("#occupation").selectOption("SETUP_BREED");
  const prepared = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(prepared.ok, true, prepared.text);
  let view = prepared.view;
  for (let guard = 0; guard < 20 && view.public.round === 1 && !view.decision; guard++) {
    const space = ["day_laborer", "fishing", "forest", "clay_pit", "reed_bank"]
      .find(id => view.legal.includes(id) && id !== "meeting_place");
    assert.ok(space, `no setup action at round ${view.public.round}: ${view.legal}`);
    view = await api("/api/play", {space, detail: "None"});
  }
  assert.equal(view.public.round, 2, "round 1 ended without a harvest");
  assert.ok(view.legal.includes("meeting_place"), "Meeting Place is available in round 2");

  await reload();
  await openSpace("meeting_place");
  await page.locator("#minor").selectOption("A084");
  const played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const before = played.view.public.players[0];
  assert.ok(before.played_cards.includes("A084"));
  assert.equal(before.supply.grain, 2, "grain is available for the special breeding");
  view = played.view;

  for (let guard = 0; guard < 20 && view.public.round === 2 && !view.decision; guard++) {
    assert.equal(view.harvest, null, "round 2 has no harvest");
    const space = ["day_laborer", "fishing", "forest", "clay_pit", "reed_bank", "farmland"]
      .find(id => view.legal.includes(id));
    assert.ok(space, `no setup action at round ${view.public.round}: ${view.legal}`);
    const detail = space === "farmland" ? {Plow: {cell: view.public.players[0].farm.findIndex(c => c.tile === "Empty")}} : "None";
    view = await api("/api/play", {space, detail});
  }
  assert.equal(view.public.round, 3, "round 2 ended (harvest-free)");
  const after = view.public.players[0];
  assert.ok(
    view.decision,
    `A084 の任意支払い・繁殖の選択が Web に表示されない: round 2終了時に supply ${JSON.stringify(before.supply)} -> ${JSON.stringify(after.supply)}, pet=${JSON.stringify(after.pet)}, decision=${JSON.stringify(view.decision)}`,
  );
  assert.deepEqual(errors, []);
});
