"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  confirmHarvestUi, driveUntil, openHarvestEditor, playMinor, playOccupation, reachFeeding,
  safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch15.cjs");

test("C034: Elephantgrass Plant offers to exchange 1 reed for 1 bonus point after harvest", {
  timeout: 240000,
  todo: "the Web feeding form has no control for C034's post-harvest reed-for-bonus-point exchange; the harvest plan never sends c034_reed_exchange",
}, async t => {
  const setupA = setupOccupation("E2E_SETUP_C034A", {food: 20, clay: 3, stone: 2, reed: 4});
  const setupB = setupOccupation("E2E_SETUP_C034B", {});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C034", "E2E_SETUP_C034A", "E2E_SETUP_C034B"],
    definitions: {E2E_SETUP_C034A: setupA, E2E_SETUP_C034B: setupB},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C034A");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe, 400);
  view = await playOccupation(ctx, "E2E_SETUP_C034B");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe, 400);
  view = await playMinor(ctx, "C034");
  assert.ok(view.public.players[0].played_cards.includes("C034"));

  view = await reachFeeding(api, view, safe);
  const editor = await openHarvestEditor(page);
  const text = await editor.textContent();
  assert.match(text, /C034|ナピアグラス/, "the feeding form must offer C034's reed-for-bonus-point exchange");
  const before = view.public.players[0].bonus_points ?? 0;
  const confirmed = await confirmHarvestUi(page);
  assert.equal(confirmed.ok, true, confirmed.text);
  const after = confirmed.view.public.players[0];
  assert.equal(after.bonus_points ?? 0, before + 1, "C034 grants 1 bonus point for 1 reed");
  assert.equal(after.supply.reed, view.public.players[0].supply.reed - 1, "1 reed is paid");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C034"));
  });
  assert.deepEqual(errors, []);
});
