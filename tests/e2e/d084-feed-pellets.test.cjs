"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, filler, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation,
  start,
} = require("./support/verify-batch20.cjs");
const {confirmHarvestUi, openHarvestEditor, reachFeeding} = require("./support/verify-batch15.cjs");

test("D084: Feed Pellets grants 1 sheep on play and offers a vegetable-for-animal feeding exchange", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_D084", {
    food: 25, wood: 10, clay: 10, reed: 10, stone: 10, grain: 3, vegetable: 3,
  }, [
    {OnPlayBuildStable: {amount: 2, wood_cost: 0, scope: "any_site"}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D084", "E2E_SETUP_D084"],
    definitions: {E2E_SETUP_D084: setup},
  });
  const {api, page, errors} = ctx;
  const choose = filler(["lessons", "meeting_place"]);
  let view = await playOccupation(ctx, "E2E_SETUP_D084");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D084") && !v.decision && !v.harvest,
    choose, 400);
  const before = view.public.players[0];
  view = await playMinor(ctx, "D084");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("D084"));
  assert.equal(animalCount(after, "sheep"), animalCount(before, "sheep") + 1,
    "D084 grants 1 sheep on play");
  view = await reachFeeding(api, view, choose);
  const editor = await openHarvestEditor(page);
  const text = await editor.textContent();
  assert.match(text, /D084|飼料ペレット/, "the feeding form must offer D084's vegetable exchange");
  await page.locator("#d084Animal").selectOption("sheep");
  const beforeFeeding = view.public.players[0];
  const confirmed = await confirmHarvestUi(page);
  assert.equal(confirmed.ok, true, confirmed.text);
  view = confirmed.view.harvest?.phase === "breeding"
    ? await api("/api/harvest", {breeding: {births: [{species: "sheep", destination: "Discard"}]}})
    : await finishHarvest(api, confirmed.view);
  const afterFeeding = view.public.players[0];
  assert.equal(animalCount(afterFeeding, "sheep"), animalCount(beforeFeeding, "sheep") + 1,
    "the vegetable is exchanged for one more sheep of an owned type");
  assert.equal(afterFeeding.supply.vegetable, beforeFeeding.supply.vegetable - 1);
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D084"));
    assert.equal(animalCount(loaded.public.players[0], "sheep"), animalCount(afterFeeding, "sheep"));
  });
  assert.deepEqual(errors, []);
});
