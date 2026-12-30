"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quietExcept, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

// Known Web gap: using a cumulative building-resource space discards a hand
// card and grants the extra accumulated good automatically (decision null),
// so the Web never lets the owner decline the optional exchange.
test("B146: Illusionist offers discarding 1 hand card for 1 extra accumulated good", {
  timeout: 300000,
  todo: "B146 auto-applies the hand-card discard with decision null instead of offering the optional exchange",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B146", {food: 20});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B146", "E2E_SETUP_B146"],
    definitions: {E2E_SETUP_B146: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B146");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietExcept());
  view = await playOccupation(ctx, "B146");
  assert.ok(view.public.players[0].played_cards.includes("B146"));
  view = await driveUntil(api, view,
    v => v.legal.includes("forest") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietExcept(["forest"]), 400);
  const handBefore = view.hand.length;
  view = await api("/api/play", {space: "forest", detail: "None"});
  assert.ok(view.decision, "B146 must ask whether to discard a hand card for an extra accumulated good");
  assert.equal(view.hand.length, handBefore, "the hand card is not discarded before the choice");
  assert.deepEqual(errors, []);
});
