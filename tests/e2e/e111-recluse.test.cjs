"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, saveReload} = require("./support/verify.cjs");

test("E111: Recluse gains 1 food at the start of a round while no minor improvement is in play", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E111"], ["E111"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await advanceUntil(api, ctx.view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  let current = await playOccupation(api, page, ctx, "E111");
  const before = current.public.players[0].supply.food;
  const round = current.public.round;
  while (current.public.round === round) {
    const space = ["forest", "clay_pit", "reed_bank"].find(id => current.legal.includes(id));
    assert.ok(space, `an idle no-food space is offered at round ${current.public.round}`);
    current = await api("/api/play", {space, detail: "None"});
  }
  assert.equal(current.public.players[0].supply.food, before + 1,
    "Recluse grants 1 food at the next round start");
  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
  assert.deepEqual(errors, []);
});
