"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

const WOOD_SPACES = ["forest", "copse", "grove"];

test("A116: Wood Cutter gains 1 extra wood when using a wood accumulation space", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A116", {food: 10});
  const ctx = await start(t, {cardIds: ["A116", "E2E_SETUP_A116"], definitions: {E2E_SETUP_A116: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A116");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A116");
  assert.ok(view.public.players[0].played_cards.includes("A116"));

  view = await drive(api, view,
    v => WOOD_SPACES.some(space => v.legal.includes(space)) && !v.decision,
    v => idleAction(v));
  const space = WOOD_SPACES.find(id => view.legal.includes(id));
  const pile = view.public.accumulations[space];
  assert.ok(pile >= 1, `${space} holds wood`);
  const before = view.public.players[0].supply.wood;
  view = await api("/api/play", {space, detail: "None"});
  const after = view.public.players[0];
  assert.equal(after.supply.wood, before + pile + 1,
    `using ${space} grants its ${pile} wood plus 1 extra wood from A116`);
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.wood, after.supply.wood);
    assert.ok(loaded.public.players[0].played_cards.includes("A116"));
  });
  assert.deepEqual(errors, []);
});
