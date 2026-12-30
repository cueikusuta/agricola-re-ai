"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds", "reed_bank", "meeting_place"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

// Known Web gap: using Forest/Copse/Grove while B131 is in play creates a
// GrantedAction (PlayMinorImprovement) in the engine, but the Web play
// response returns decision null: the optional immediate minor improvement is
// never offered.
test("B131: Equipper offers to play a minor improvement after using a wood accumulation space", {
  timeout: 180000,
  todo: "the GrantedAction PlayMinorImprovement offer is not presented by the Web; using Forest returns decision null",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B131", {food: 20});
  const minor = {id: "E2E_MINOR_B131", kind: "minor_improvement", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B131", "E2E_SETUP_B131", "E2E_MINOR_B131"],
    definitions: {E2E_SETUP_B131: setup, E2E_MINOR_B131: minor},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B131");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick);
  view = await playOccupation(ctx, "B131");
  assert.ok(view.public.players[0].played_cards.includes("B131"));
  view = await driveUntil(api, view,
    v => v.legal.includes("forest") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < 2 && !v.decision && !v.harvest, quietPick, 400);
  view = await api("/api/play", {space: "forest", detail: "None"});
  assert.ok(view.decision, "B131 must offer playing 1 minor improvement after Forest");
  await page.reload();
  await page.waitForFunction(() => state?.decision && !busy);
  assert.ok(await page.locator("#actions button").count() > 0,
    "the minor improvement choice must be operable in the browser");
  assert.deepEqual(errors, []);
});
