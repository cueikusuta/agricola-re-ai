"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, definitionMap, makeSet, findSeed} = require("./optional-choice-helpers.cjs");

// C084 ライ麦飼料 (Perennial Rye): "収穫のない各ラウンドの終わりに、小麦1を
// 払うことで家畜ちょうど1種類を繁殖できる。" The payment and breeding are
// optional (spec optional = true). At a harvest-free round end the engine
// currently pays 1 grain and breeds automatically without offering a choice.
test("C084: a harvest-free round end offers the optional grain-for-breeding choice", {
  timeout: 120000,
  todo: "C084 の SpecialBreed は収穫のないラウンド終了時に小麦と繁殖可能な家畜がいると確認なしで自動支払い・繁殖（小麦-1・家畜+1）し、『小麦1を払うことで家畜ちょうど1種類を繁殖できる』の任意選択を Web に出さない",
}, async t => {
  const {page, errors} = await openBrowser(t);
  const {api, uiPost, openSpace, reload} = client(page);
  const defs = await definitionMap(page);
  const breeder = {
    id: "SETUP_BREED", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayBuildStable: {amount: 2, wood_cost: 0, scope: "any_site"}},
      {OnPlayGainAnimal: {animal: "sheep", amount: 2}},
      {OnPlayGain: {good: "grain", amount: 2}},
    ],
  };
  const secondOccupation = {
    id: "SETUP_OCC", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "food", amount: 5}}],
  };
  const cardSet = makeSet([defs.C084, breeder, secondOccupation], 2);
  await findSeed(api, 2, cardSet, ["C084", "SETUP_BREED", "SETUP_OCC"]);
  await reload();

  await openSpace("lessons");
  await page.locator("#occupation").selectOption("SETUP_BREED");
  let played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  let view = played.view;
  for (let guard = 0; guard < 20 && !(view.legal.includes("lessons") && view.public.round >= 2); guard++) {
    const space = ["day_laborer", "fishing", "forest", "clay_pit", "reed_bank"]
      .find(id => view.legal.includes(id));
    assert.ok(space, `no setup action at round ${view.public.round}: ${view.legal}`);
    view = await api("/api/play", {space, detail: "None"});
  }
  await reload();
  await openSpace("lessons");
  await page.locator("#occupation").selectOption("SETUP_OCC");
  played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.public.players[0].played_cards.filter(id => !id.startsWith("FILL_")).length, 2);
  view = played.view;
  for (let guard = 0; guard < 20 && !view.legal.includes("meeting_place"); guard++) {
    if (view.harvest) throw new Error("harvest reached before playing C084");
    const space = ["day_laborer", "fishing", "forest", "clay_pit", "reed_bank"]
      .find(id => view.legal.includes(id));
    assert.ok(space, `no setup action at round ${view.public.round}: ${view.legal}`);
    view = await api("/api/play", {space, detail: "None"});
  }
  assert.ok(view.legal.includes("meeting_place"), "Meeting Place is available with 2 occupations played");
  const roundPlayed = view.public.round;
  assert.ok([1, 2, 3, 5, 6, 8, 10, 12].includes(roundPlayed), `C084 plays in harvest-free round ${roundPlayed}`);
  const prePlaySupply = view.public.players[0].supply;
  assert.ok(prePlaySupply.grain >= 1, "grain is available for the special breeding");

  await reload();
  await openSpace("meeting_place");
  await page.locator("#minor").selectOption("C084");
  played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.ok(played.view.public.players[0].played_cards.includes("C084"));
  assert.ok(prePlaySupply.food >= 1, "C084's 1 food cost is affordable");
  view = played.view;

  for (let guard = 0; guard < 20 && view.public.round === roundPlayed && !view.decision; guard++) {
    const space = ["day_laborer", "fishing", "forest", "clay_pit", "reed_bank", "farmland"]
      .find(id => view.legal.includes(id));
    assert.ok(space, `no setup action at round ${view.public.round}: ${view.legal}`);
    const detail = space === "farmland" ? {Plow: {cell: view.public.players[0].farm.findIndex(c => c.tile === "Empty")}} : "None";
    view = await api("/api/play", {space, detail});
  }
  const after = view.public.players[0];
  assert.ok(
    view.decision,
    `C084 の任意支払い・繁殖の選択が Web に表示されない: round ${roundPlayed}終了時に supply ${JSON.stringify(prePlaySupply)} -> ${JSON.stringify(after.supply)}, pet=${JSON.stringify(after.pet)}, decision=${JSON.stringify(view.decision)}`,
  );
  assert.deepEqual(errors, []);
});
