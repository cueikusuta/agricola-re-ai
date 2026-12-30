"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A074: Stable Tree schedules 1 wood on the next 3 round spaces after a stable build", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A074", {wood: 10, food: 8, reed: 4});
  const ctx = await start(t, {cardIds: ["A074", "E2E_SETUP_A074"], definitions: {E2E_SETUP_A074: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A074");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  view = await playMinor(ctx, "A074");
  assert.ok(view.public.players[0].played_cards.includes("A074"));

  view = await drive(api, view, v => v.legal.includes("farm_expansion") && !v.decision, v => idleAction(v));
  const round = view.public.round;
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
  const woodBefore = view.public.players[0].supply.wood;
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [], stables: [cell]}}});
  const built = view.public.players[0];
  assert.equal(built.farm[cell].stable, true);
  assert.equal(built.supply.wood, woodBefore - 2, "a stable costs 2 wood");
  for (const target of [round + 1, round + 2, round + 3]) {
    const entry = built.round_space_deliveries[String(target)]?.[0];
    assert.equal(entry?.card_id, "A074", `round ${target} carries A074's wood`);
    assert.deepEqual(entry.payload, {good: {good: "wood", amount: 1}});
  }

  const woodAfterBuild = built.supply.wood;
  view = await drive(api, view, v => v.public.round === round + 1 && !v.decision, v => idleAction(v));
  assert.equal(view.public.players[0].supply.wood, woodAfterBuild + 1,
    "the round-start delivery adds 1 wood");
  assert.equal(view.public.players[0].round_space_deliveries[String(round + 1)], undefined,
    "the collected round delivery is removed");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A074"));
    assert.equal(loaded.public.players[0].supply.wood, view.public.players[0].supply.wood);
  });
  assert.deepEqual(errors, []);
});
