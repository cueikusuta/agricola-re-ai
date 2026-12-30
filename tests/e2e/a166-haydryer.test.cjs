"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

// Known gap: A166's optional before-harvest cattle purchase is not presented by
// the Web. At the harvest start the browser response carries `decision: null`
// and the harvest proceeds without the offer. Enable once the optional Web
// decision is wired.
test("A166: Haydryer offers to buy 1 cattle for 4 food minus 1 per pasture before each harvest", {
  timeout: 240000,
  todo: "A166's before-harvest optional cattle purchase is not presented in the Web (decision null)",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A166", {food: 20, wood: 16, reed: 4});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["A166", "E2E_SETUP_A166"],
    definitions: {E2E_SETUP_A166: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A166");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "A166", "lessons");
  assert.ok(view.public.players[0].played_cards.includes("A166"));

  for (let step = 0; step < 120 && !view.harvest && !view.decision; step++) {
    if (view.public.finished) break;
    const action = safe(view);
    assert.ok(action, `no safe action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.ok(view.decision, "an optional cattle purchase decision is offered before the harvest");
  assert.deepEqual(errors, []);
});
