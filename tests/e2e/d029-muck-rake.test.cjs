"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-batch17.cjs");
const {richSetup} = require("./support/verify-batch19.cjs");

test("D029: Muck Rake scores 1 bonus point for one unfenced stable with a single species", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D029");
  const ctx = await start(t, {players: 2, cardIds: ["D029", "E2E_SETUP_D029"], definitions: {E2E_SETUP_D029: setup}});
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_D029") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "E2E_SETUP_D029");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D029") && !v.decision,
    idle, 300);
  view = await playMinor(ctx, "D029");
  assert.equal(view.standings.scores[0].categories.card_bonus, 0);
  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision,
    idle, 300);
  const cell = view.detail_hints.farm_expansion.stable_cells[0];
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [], stables: [cell]}}});
  view = await driveUntil(api, view,
    v => v.legal.includes("sheep_market") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 &&
      (v.public.animal_accumulations?.sheep_market ?? 0) >= 1 && !v.decision,
    idle, 400);
  const accumulated = view.public.animal_accumulations.sheep_market;
  await ctx.reload();
  await ctx.openSpace("sheep_market");
  await page.locator("#animalStables").fill(String(cell));
  await page.locator("#discard").fill(String(accumulated - 1));
  const response = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(response.ok, true, response.text);
  assert.equal(response.view.public.players[0].farm[cell].stable_animal, "sheep");
  assert.equal(response.view.standings.scores[0].categories.card_bonus, 1,
    "exactly one single-animal unfenced stable scores 1 point");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.standings.scores[0].categories.card_bonus, 1);
  });
  assert.deepEqual(errors, []);
});
