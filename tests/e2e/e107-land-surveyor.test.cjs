"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, emptyCell, fieldCount, finishHarvest, openHand, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch25.cjs");
const SAFE = ["clay_pit", "reed_bank", "fishing", "day_laborer", "traveling_players"];

// E107 土地調査士 (Land Surveyor): in each harvest field phase, gain
// 1/2/3/4 food with 2/4/6/7+ fields.
test("E107: 2 fields earn 1 food in the harvest field phase", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E107", "E2E_SETUP_E107"],
    definitions: {E2E_SETUP_E107: richOccupation("E2E_SETUP_E107")},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E107", "E107");
  while (fieldCount(view.public.players[0]) < 2) {
    view = await driveQuiet(api, view,
      v => v.legal.includes("farmland") && v.public.active_player === 0 &&
        v.public.workers_placed[0] < v.public.work_quota[0]);
    const cell = emptyCell(view);
    view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  }
  assert.equal(fieldCount(view.public.players[0]), 2);
  view = await playOccupation(ctx, "E107");
  assert.ok(view.public.players[0].played_cards.includes("E107"));
  let last = view;
  for (let step = 0; step < 900 && !view.harvest; step++) {
    assert.equal(view.decision, null);
    last = view;
    const space = SAFE.find(id => view.legal.includes(id));
    assert.ok(space, `a food-neutral space at round ${view.public.round}`);
    view = await api("/api/play", {space, detail: "None"});
  }
  assert.ok(view.harvest, "the harvest opens");
  assert.equal(view.harvest.phase, "feeding");
  assert.equal(view.harvest.preview.players[0].supply.food,
    last.public.players[0].supply.food + 1,
    "2 fields add 1 food in the field phase");
  view = await finishHarvest(api, view);
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E107"));
    assert.ok(loaded.public.round > 4, "the harvest finished and the game advanced");
  });
  assert.deepEqual(errors, []);
});
