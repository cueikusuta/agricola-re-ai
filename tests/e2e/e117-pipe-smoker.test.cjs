"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, emptyCell, finishHarvest, openHand, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch25.cjs");
const SAFE = ["clay_pit", "reed_bank", "fishing", "day_laborer", "traveling_players"];

// E117 パイプ喫煙家 (Pipe Smoker): at the start of each harvest, with at
// least 1 grain field, gain 2 wood.
test("E117: a grain field adds 2 wood at the harvest start", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E117", "E2E_SETUP_E117"],
    definitions: {E2E_SETUP_E117: richOccupation("E2E_SETUP_E117")},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E117", "E117");
  view = await playOccupation(ctx, "E117");
  assert.ok(view.public.players[0].played_cards.includes("E117"));
  view = await driveQuiet(api, view,
    v => v.legal.includes("farmland") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0]);
  let cell = emptyCell(view);
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  view = await driveQuiet(api, view,
    v => (v.legal.includes("grain_utilization") || v.legal.includes("cultivation")) &&
      v.public.active_player === 0 && v.public.workers_placed[0] < v.public.work_quota[0]);
  cell = view.public.players[0].farm.findIndex(c => c.tile && typeof c.tile === "object" && c.tile.Field);
  const sowSpace = view.legal.includes("grain_utilization") ? "grain_utilization" : "cultivation";
  view = await api("/api/play", {
    space: sowSpace,
    detail: {Sow: {plantings: [{cell, crop: "grain", extra: false}], bake: 0}},
  });
  assert.equal(view.public.players[0].farm[cell].tile.Field.crop, "grain");
  let last = view;
  for (let step = 0; step < 900 && !view.harvest; step++) {
    assert.equal(view.decision, null);
    last = view;
    const space = SAFE.find(id => view.legal.includes(id));
    assert.ok(space, `a wood-neutral space at round ${view.public.round}`);
    view = await api("/api/play", {space, detail: "None"});
  }
  assert.ok(view.harvest);
  assert.equal(view.harvest.preview.players[0].supply.wood,
    last.public.players[0].supply.wood + 2,
    "the grain field adds 2 wood at the harvest start");
  view = await finishHarvest(api, view);
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E117"));
    assert.ok(loaded.public.round > 4, "the harvest finished and the game advanced");
  });
  assert.deepEqual(errors, []);
});
