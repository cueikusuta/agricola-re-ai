"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

// Known gap: B081 prints "may take 1" from at most one qualified accumulation
// space before each work phase. The Web never offers that optional choice;
// the engine takes automatically with a fixed priority.
test("B081: Handcart offers the optional threshold accumulation take before the work phase", {
  timeout: 240000,
  todo: "B081's optional take is applied automatically with a fixed priority and decision null",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B081", {wood: 3, food: 24});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B081", "E2E_SETUP_B081"],
    definitions: {E2E_SETUP_B081: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B081");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  view = await playMinor(ctx, "B081");
  assert.ok(view.public.players[0].played_cards.includes("B081"));

  const choose = v => {
    const space = ["day_laborer", "grain_seeds", "fishing", "meeting_place"].find(id => v.legal.includes(id));
    return space ? [space, "None"] : null;
  };
  let ready = false;
  for (let step = 0; step < 200 && !ready; step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (view.public.finished) break;
    const acc = view.public.accumulations ?? {};
    ready = (acc.clay_pit ?? 0) >= 5 || (acc.forest ?? 0) >= 6 ||
      (acc.reed_bank ?? 0) >= 4 || (acc.western_quarry ?? 0) >= 4 ||
      (acc.eastern_quarry ?? 0) >= 4;
    if (!ready) {
      assert.equal(view.decision, null, "no decision is offered at ordinary round starts");
      const action = choose(view);
      assert.ok(action, `no action at round ${view.public.round}`);
      view = await api("/api/play", {space: action[0], detail: action[1]});
    }
  }
  assert.ok(ready, "an accumulation space reached the take threshold");
  assert.ok(view.decision, "the printed optional take must be offered as a choice");
  assert.deepEqual(errors, []);
});
