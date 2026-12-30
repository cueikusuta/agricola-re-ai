"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  confirmHarvestUi, driveUntil, openHarvestEditor, playMinor, playOccupation, reachFeeding,
  safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch15.cjs");

test("C063: Craft Brewery offers 1 supply grain plus 1 field grain for 4 food and 2 bonus points", {
  timeout: 300000,
  todo: "the Web feeding form has no control for C063's brew exchange; the harvest plan never sends c063_brew",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C063", {food: 20, wood: 4, clay: 3, grain: 2});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C063", "E2E_SETUP_C063"],
    definitions: {E2E_SETUP_C063: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C063");

  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe, 400);
  const cell = view.detail_hints.farmland.plow_cells[0];
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  view = await driveUntil(api, view,
    v => v.legal.includes("grain_utilization") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe, 400);
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [{cell, crop: "grain", extra: false}], baking: []}},
  });

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe, 400);
  view = await playMinor(ctx, "C063");
  assert.ok(view.public.players[0].played_cards.includes("C063"));

  view = await reachFeeding(api, view, safe);
  const editor = await openHarvestEditor(page);
  const text = await editor.textContent();
  assert.match(text, /C063|クラフトビール/, "the feeding form must offer C063's brew exchange");
  const before = view.public.players[0];
  const confirmed = await confirmHarvestUi(page);
  assert.equal(confirmed.ok, true, confirmed.text);
  const after = confirmed.view.public.players[0];
  assert.equal((after.bonus_points ?? 0), (before.bonus_points ?? 0) + 2,
    "C063 grants 2 bonus points");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C063"));
  });
  assert.deepEqual(errors, []);
});
