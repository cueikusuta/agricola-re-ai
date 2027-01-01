"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

const MATERIAL_SPACES = [
  "forest", "copse", "grove", "clay_pit", "hollow", "reed_bank",
  "western_quarry", "eastern_quarry",
];

test("A107: Catcher grants 1 food when using a material space whose pile matched the worker ordinal", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A107", {food: 12});
  const ctx = await start(t, {cardIds: ["A107", "E2E_SETUP_A107"], definitions: {E2E_SETUP_A107: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A107");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A107");
  assert.ok(view.public.players[0].played_cards.includes("A107"));

  let observed = null;
  for (let guard = 0; guard < 300 && !observed; guard++) {
    if (view.harvest) {
      const {finishHarvestApi} = require("./support/verify-batch2.cjs");
      view = await finishHarvestApi(api, view);
      continue;
    }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    if (view.public.finished) break;
    const ordinal = (view.public.workers_placed?.[0] ?? 0) + 1;
    const target = ordinal === 1 ? 5 : ordinal === 2 ? 4 : ordinal === 3 ? 3 : null;
    const space = target === null
      ? null
      : MATERIAL_SPACES.find(id => view.legal.includes(id) && view.public.accumulations[id] === target);
    if (space) {
      const pile = view.public.accumulations[space];
      const foodBefore = view.public.players[0].supply.food;
      view = await api("/api/play", {space, detail: "None"});
      const after = view.public.players[0];
      assert.equal(after.supply.food, foodBefore + 1,
        `the ${ordinal}th worker on ${space} with ${pile} goods grants 1 food`);
      observed = {space, ordinal, pile};
      break;
    }
    const action = idleAction(view);
    assert.ok(action, `no legal idle action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(observed, "a material space pile matching the worker ordinal was reached");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A107"));
    assert.equal(loaded.public.players[0].supply.food, view.public.players[0].supply.food);
  });
  assert.deepEqual(errors, []);
});
