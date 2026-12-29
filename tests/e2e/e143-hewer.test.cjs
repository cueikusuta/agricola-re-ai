"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, saveReload} = require("./support/verify.cjs");

const NO_CLAY_SPACES = ["forest", "copse", "grove", "reed_bank", "farmland", "meeting_place"];

function noClayAction(view) {
  for (const space of NO_CLAY_SPACES) {
    if (!view.legal.includes(space)) continue;
    if (space !== "farmland") return {space, detail: "None"};
    const player = view.public.players[view.public.active_player];
    const cell = player.farm.findIndex(entry => entry.tile === "Empty");
    if (cell >= 0) return {space, detail: {Plow: {cell}}};
  }
  return null;
}

test("E143: Hewer gains 1 stone and 1 food when every clay accumulation space is empty at round end", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E143"], ["E143"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = ctx.view;
  while (view.public.round < 3) {
    const action = noClayAction(view);
    assert.ok(action, `a clay-free setup action is offered at round ${view.public.round}`);
    view = await api("/api/play", action);
    assert.equal(view.decision, null, "no decision during setup");
  }
  await reload();
  const stated = await ctx.api("/api/play", {space: "lessons", detail: {PlayOccupation: {card_id: "E143"}}});
  assert.ok(stated.public.players[0].played_cards.includes("E143"));
  let current = stated;
  const before = current.public.players[0].supply;
  const round = current.public.round;
  while (current.public.round === round) {
    const action = noClayAction(current);
    assert.ok(action, `a clay-free action is offered at round ${round}`);
    current = await api("/api/play", action);
    assert.equal(current.decision, null, "no unexpected decision during the hewer round");
  }
  const after = current.public.players[0].supply;
  assert.equal(after.stone, before.stone + 1, "Hewer adds 1 stone");
  assert.equal(after.food, before.food + 1, "Hewer adds 1 food");
  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
  assert.deepEqual(errors, []);
});
