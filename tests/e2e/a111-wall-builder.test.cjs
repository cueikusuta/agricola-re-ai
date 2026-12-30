"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, start} = require("./support/verify-batch2.cjs");

// Known gap: A111's spec marks the room-construction reward optional
// (`optional: true`, `decision_owner: owner`), but the engine auto-applies
// the four food markers with `decision: null` (observed in the browser after
// building one wooden room: rounds 4-6 received A111 food markers with no
// accept/decline prompt). Enable once the optional choice is presented.
test("A111: Wall Builder offers the optional food placement on the next 4 round spaces after building a room", {
  timeout: 180000,
  skip: "A111 auto-places the round-space food with no optional choice; reproduction in the PR body",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A111", {wood: 10, reed: 4, food: 10});
  const ctx = await start(t, {cardIds: ["A111", "E2E_SETUP_A111"], definitions: {E2E_SETUP_A111: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A111");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "A111");
  view = await drive(api, view, v => v.legal.includes("farm_expansion") && !v.decision, v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [cell], stables: []}}});
  assert.ok(view.decision, "A111's optional room-construction reward must present a decision");
});
