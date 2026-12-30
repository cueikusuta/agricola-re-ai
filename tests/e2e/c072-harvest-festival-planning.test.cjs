"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, setupOccupation, start, quietPick,
} = require("./support/verify-batch16.cjs");

async function playOccupationAt(ctx, api, view, id) {
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes(id),
    quietPick, 400);
  return playOccupation(ctx, id);
}

test("C072: Harvest Festival Planning grants a major or minor improvement action after play", {
  timeout: 300000,
  todo: "C072 grants no major-or-minor improvement action in the Web: playing it returns decision null and adds no free action",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C072", {food: 20, wood: 12, clay: 8, reed: 6, stone: 6});
  const fill = setupOccupation("E2E_FILL_C072", {});
  const cheapMinor = {id: "E2E_MINOR_C072", kind: "minor_improvement", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C072", "E2E_SETUP_C072", "E2E_FILL_C072", "E2E_MINOR_C072"],
    definitions: {E2E_SETUP_C072: setup, E2E_FILL_C072: fill, E2E_MINOR_C072: cheapMinor},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C072");
  view = await playOccupationAt(ctx, api, view, "E2E_FILL_C072");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C072");
  assert.ok(view.public.players[0].played_cards.includes("C072"));
  assert.ok(view.decision, "C072 must grant a major or minor improvement action after playing");
  assert.deepEqual(errors, []);
});
