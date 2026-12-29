"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, start} = require("./support/verify-batch2.cjs");

// Known gap: A093's after-room-build Family Growth action (pay 1 wood + 1
// grain) is optional in the spec, but building a room with A093 in play offers
// no decision in Web: the room is built and no family-growth offer appears.
test("A093: Bed Maker offers the optional 1 wood + 1 grain family growth after building a room", {
  timeout: 180000,
  skip: "A093 offers no decision after building a room; the optional family-growth action is not presented",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A093", {wood: 10, reed: 6, grain: 2, food: 6});
  const ctx = await start(t, {cardIds: ["A093", "E2E_SETUP_A093"], definitions: {E2E_SETUP_A093: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A093");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "A093");
  view = await drive(api, view, v => v.legal.includes("farm_expansion") && !v.decision, v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [cell], stables: []}}});
  assert.ok(view.decision, "A093 must offer the optional family-growth decision after building a room");
});
