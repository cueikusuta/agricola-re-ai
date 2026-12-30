"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds", "meeting_place"].find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

// Known Web gap: B127's printed exchange is optional (in round 5+, spend
// 1 stone, 1 grain, 1 vegetable and 1 sheep to grow the family). The engine
// applies it automatically at play time with decision null, so there is no
// accept/decline choice in the Web UI.
test("B127: Seducer offers the optional family growth exchange from round 5", {
  timeout: 240000,
  todo: "B127 auto-applies the exchange or nothing with decision null and never offers the choice",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B127", {food: 24, wood: 8, stone: 2, grain: 2, vegetable: 2});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B127", "E2E_SETUP_B127"],
    definitions: {E2E_SETUP_B127: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B127");
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1]]}}});
  view = await driveUntil(api, view,
    v => v.legal.includes("sheep_market") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest, quietPick, 400);
  const amount = view.public.animal_accumulations.sheep_market;
  const pastureId = view.public.players[0].pastures[0].id;
  view = await api("/api/play", {
    space: "sheep_market",
    detail: {Animals: {
      animal: "sheep", to_pastures: [[pastureId, 1]], to_stables: [],
      pet: false, cook: 0, discard: Math.max(0, amount - 1),
    }},
  });
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.public.round >= 5 && !v.decision && !v.harvest, quietPick, 500);
  const familyBefore = view.public.players[0].family;
  view = await playOccupation(ctx, "B127");
  assert.ok(view.public.players[0].played_cards.includes("B127"));
  assert.ok(view.decision, "B127 must offer the optional family growth exchange");
  assert.equal(view.public.players[0].family, familyBefore, "family does not grow before the choice");
  assert.deepEqual(errors, []);
});
