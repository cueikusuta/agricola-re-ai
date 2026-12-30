"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A124: Knapper gains 1 stone before using an action space card revealed in rounds 5-7", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A124", {food: 12});
  const ctx = await start(t, {cardIds: ["A124", "E2E_SETUP_A124"], definitions: {E2E_SETUP_A124: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A124");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A124");
  assert.ok(view.public.players[0].played_cards.includes("A124"));

  view = await drive(api, view,
    v => v.public.revealed.length >= 7 && !v.decision
      && v.legal.some(space => v.public.revealed.slice(4, 7).includes(space)),
    v => idleAction(v));
  const slotSpaces = view.public.revealed.slice(4, 7);
  assert.equal(slotSpaces.length, 3, "three round-space cards sit in slots 5-7");
  const space = view.legal.find(id => slotSpaces.includes(id));
  assert.ok(space, "a slot 5-7 action space is available");
  const before = view.public.players[0].supply.stone;
  const pile = view.public.accumulations[space] ?? 0;
  view = await api("/api/play", {space, detail: "None"});
  const after = view.public.players[0];
  assert.equal(after.supply.stone, before + pile + 1,
    `using ${space} grants 1 stone from A124 before the normal action`);
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.stone, after.supply.stone);
    assert.ok(loaded.public.players[0].played_cards.includes("A124"));
  });
  assert.deepEqual(errors, []);
});
