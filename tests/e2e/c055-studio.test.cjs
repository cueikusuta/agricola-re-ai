"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  confirmHarvestUi, driveUntil, finishHarvest, openHarvestEditor, playMinor, playOccupation,
  reachFeeding, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch15.cjs");

test("C055: Studio offers to turn wood or clay into 2 food or stone into 3 food in the feeding phase", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C055", {food: 20, clay: 3, reed: 3, wood: 2, stone: 2});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C055", "E2E_SETUP_C055"],
    definitions: {E2E_SETUP_C055: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C055");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe, 400);
  view = await playMinor(ctx, "C055");
  assert.ok(view.public.players[0].played_cards.includes("C055"));

  view = await reachFeeding(api, view, safe);
  const meals = view.feeding_hints.owed_food;
  const before = view.public.players[0].supply;
  const editor = await openHarvestEditor(page);
  const text = await editor.textContent();
  assert.match(text, /C055|アトリエ/, "the feeding form must offer C055's cooking conversions");
  await page.selectOption("#c055Convert", "wood");
  const confirmed = await confirmHarvestUi(page);
  assert.equal(confirmed.ok, true, confirmed.text);
  view = await finishHarvest(api, confirmed.view);
  const after = view.public.players[0].supply;
  assert.equal(after.wood, before.wood - 1, "the selected wood is paid");
  assert.equal(after.food, before.food + 2 - meals, "wood converts to 2 food after paying the meals");
  assert.notEqual(after.food, before.food - meals, "declining C055 would leave no conversion food");
  assert.equal(after.clay, before.clay, "unselected clay is untouched");
  assert.equal(after.stone, before.stone, "unselected stone is untouched");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C055"));
  });
  assert.deepEqual(errors, []);
});
