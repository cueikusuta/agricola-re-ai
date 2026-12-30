"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

// Known gap: A137's after-worker optional take from the other accumulation
// space (`after_worker_optional_take_other_accumulation`) is not presented by
// the Web. After using the Reed Bank with sheep on the Sheep Market, the
// browser response carries `decision: null`, so the owner never gets the
// optional 1-good take. Enable once the optional Web decision is wired.
test("A137: Riverine Shepherd offers the optional 1 good from the other accumulation space", {
  timeout: 180000,
  todo: "A137's after-worker optional take from the other accumulation space is not presented in the Web (decision null)",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A137", {food: 30});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["A137", "E2E_SETUP_A137"],
    definitions: {E2E_SETUP_A137: setup},
  });
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A137");
  view = await playOccupation(ctx, "A137", "extra_lessons");
  assert.ok(view.public.players[0].played_cards.includes("A137"));
  view = await driveUntil(api, view, v => v.legal.includes("reed_bank") &&
    (v.public.animal_accumulations?.sheep_market ?? 0) > 0, safe);
  view = await api("/api/play", {space: "reed_bank", detail: "None"});
  assert.ok(view.decision, "an optional take decision is offered after using the Reed Bank");
});
