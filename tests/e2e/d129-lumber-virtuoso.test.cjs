"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playOccupation, richSetup, start,
} = require("./support/verify-batch21.cjs");

const owner = view => view.public.players[0];

// D129 材木の名手 (Lumber Virtuoso): at harvest start, with at least 5 wood
// in stock, may discard wood down to 5 and take Build Stables or Build Wood
// Rooms at the normal cost.
test("D129: at harvest start with 5+ wood the browser presents the harvest choice", {
  timeout: 400000,
  todo: "収穫開始時（FieldPhase ウィンドウ）の D129 任意オファーが Web に提示されず、decision null のまま収穫が自動進行する",
}, async t => {
  const setup = richSetup("E2E_SETUP_D129");
  const ctx = await start(t, {
    players: 3,
    cardIds: ["D129", "E2E_SETUP_D129"],
    definitions: {E2E_SETUP_D129: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D129"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D129");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D129") && !v.decision && !v.harvest,
    idle, 600);
  view = await playOccupation(ctx, "D129");
  assert.ok(owner(view).played_cards.includes("D129"));
  let found = null;
  for (let step = 0; step < 600 && !view.public.finished; step++) {
    if (view.decision) { found = view.decision; break; }
    if (view.harvest) {
      if (view.harvest.phase === "field") { found = view.harvest; break; }
      view = await finishHarvest(api, view);
      continue;
    }
    const action = idle(view);
    assert.ok(action, `no filler action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.ok(found && JSON.stringify(found).includes("D129"),
    "the D129 harvest-start option is presented to the browser");
  assert.deepEqual(errors, []);
});
