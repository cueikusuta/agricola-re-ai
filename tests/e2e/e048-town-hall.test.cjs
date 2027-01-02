"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richOccupation, safe, saveReload, start,
} = require("./support/verify-batch23.cjs");

const FEED = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
  extra_crafting: [],
};

async function nextFeeding(api, view) {
  let current = view;
  let foodBeforeHarvest = current.public.players[0].supply.food;
  for (let step = 0; step < 400; step++) {
    if (current.decision) throw new Error(`unexpected decision ${current.decision.type}`);
    if (current.harvest) {
      if (current.harvest.phase === "feeding") {
        return {view: current, foodBeforeHarvest};
      }
      current = await api("/api/harvest", {breeding: {births: []}});
      continue;
    }
    if (current.public.finished) throw new Error("game finished before the feeding phase");
    const action = safe(current);
    assert.ok(action, `no safe action at round ${current.public.round}`);
    foodBeforeHarvest = current.public.players[0].supply.food;
    current = await api("/api/play", {space: action[0], detail: action[1]});
  }
  throw new Error("feeding phase not reached");
}

async function settleHarvest(api, view) {
  let current = view;
  while (current.harvest) {
    assert.equal(current.harvest.phase, "breeding", "only breeding remains after feeding");
    current = await api("/api/harvest", {breeding: {births: []}});
  }
  return current;
}

async function renovate(api, view, target) {
  let current = view;
  current = await driveUntil(api, current,
    v => v.legal.includes("house_redevelopment") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.public.workers_placed[0] < v.public.work_quota[0],
    safe, 600);
  current = await api("/api/play", {
    space: "house_redevelopment",
    detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
  });
  assert.equal(current.public.players[0].house, target);
  return current;
}

// E048 町役場 (Town Hall): minor improvement, cost 2 wood + 2 clay, 2 printed
// points. Each harvest feeding phase, a clay house yields 1 food and a stone
// house yields 2 food.
test("E048: a clay house pays 1 food and a stone house 2 food at each feeding phase", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E048", "E2E_SETUP_E048"],
    definitions: {E2E_SETUP_E048: richOccupation("E2E_SETUP_E048")},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E048"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E048");
  view = await renovate(api, view, "clay");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E048"),
    safe, 600);
  const before = view.public.players[0];
  view = await playMinor(ctx, "E048");
  assert.ok(view.public.players[0].played_cards.includes("E048"));
  assert.equal(view.public.players[0].supply.wood, before.supply.wood - 2, "pays 2 wood");
  assert.equal(view.public.players[0].supply.clay, before.supply.clay - 2, "pays 2 clay");
  assert.equal(view.standings.scores[0].categories.cards, 2, "printed 2 points");

  let feeding = await nextFeeding(api, view);
  const family = feeding.view.public.players[0].family;
  let resolved = await api("/api/harvest", {feeding: FEED});
  resolved = await settleHarvest(api, resolved);
  assert.equal(resolved.public.players[0].supply.food,
    feeding.view.public.players[0].supply.food - family * 2 + 1,
    "the clay house yields 1 food in the feeding phase");

  view = await renovate(api, resolved, "stone");
  feeding = await nextFeeding(api, view);
  resolved = await api("/api/harvest", {feeding: FEED});
  resolved = await settleHarvest(api, resolved);
  const after = resolved.public.players[0];
  assert.equal(after.supply.food, feeding.view.public.players[0].supply.food - family * 2 + 2,
    "the stone house yields 2 food in the feeding phase");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E048"));
    assert.equal(loaded.public.players[0].house, "stone");
  });
  assert.deepEqual(errors, []);
});
