"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {finishHarvestApi, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

const IDLE_SPACES = [
  "day_laborer", "fishing", "grain_seeds", "traveling_players", "hollow",
];

async function advance(ctx, view, predicate, maxSteps = 160) {
  for (let step = 0; step < maxSteps; step++) {
    if (view.harvest) {
      view = await finishHarvestApi(ctx.api, view);
      continue;
    }
    assert.equal(view.decision, null, "no card decision expected during setup");
    if (predicate(view)) return view;
    const space = IDLE_SPACES.find(id => view.legal.includes(id));
    assert.ok(space, "an idle space exists to advance the round");
    view = await ctx.api("/api/play", {space, detail: "None"});
  }
  throw new Error("could not reach the requested state");
}

test("A082: Work Certificate offers the optional building-resource take after an action space", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A082", {food: 30});
  const setupB = setupOccupation("E2E_SETUP_A082_B");
  const setupC = setupOccupation("E2E_SETUP_A082_C");
  const ctx = await start(t, {
    cardIds: ["A082", "E2E_SETUP_A082", "E2E_SETUP_A082_B", "E2E_SETUP_A082_C"],
    definitions: {
      E2E_SETUP_A082: setup,
      E2E_SETUP_A082_B: setupB,
      E2E_SETUP_A082_C: setupC,
    },
  });
  const {api} = ctx;
  let view = ctx.view;
  for (const id of ["E2E_SETUP_A082", "E2E_SETUP_A082_B", "E2E_SETUP_A082_C"]) {
    view = await advance(ctx, view, current => current.legal.includes("lessons"));
    view = await playOccupation(ctx, id);
  }
  assert.ok(view.public.players[0].played_cards.includes("E2E_SETUP_A082_C"));
  view = await advance(ctx, view, current => current.legal.includes("meeting_place"));
  view = await playMinor(ctx, "A082");
  assert.ok(view.public.players[0].played_cards.includes("A082"));

  let offer = null;
  for (let step = 0; step < 120 && !view.public.finished; step++) {
    if (view.harvest) {
      view = await finishHarvestApi(api, view);
      continue;
    }
    if (view.decision) {
      assert.equal(view.decision.type, "a082_take_building_resource");
      if (view.decision.candidates.length >= 2) {
        offer = view.decision;
        break;
      }
      view = await api("/api/decision", {
        decision_id: view.decision.decision_id,
        confirmed: false,
      });
      continue;
    }
    const space = IDLE_SPACES.find(id => view.legal.includes(id));
    assert.ok(space, "an idle space exists to advance the round");
    view = await api("/api/play", {space, detail: "None"});
  }
  assert.ok(offer, "A082 must offer at least two building-resource candidates once piles hold 4+");
  assert.ok(offer.candidates.every(candidate => candidate.count >= 4),
    "every candidate pile must hold at least four building resources");

  let reloaded = null;
  await saveReload(ctx, saved => {
    assert.equal(saved.decision.type, "a082_take_building_resource");
    assert.deepEqual(saved.decision.candidates, offer.candidates);
    reloaded = saved;
  });
  view = reloaded;

  const before = view.public.players[0];
  const chosen = offer.candidates[1];
  const beforePile = view.public.accumulations[chosen.space] ?? 0;
  const invalid = await ctx.page.request.post(
    new URL("/api/decision", ctx.page.url()).href,
    {headers: {"content-type": "application/json"}, data: {
      decision_id: view.decision.decision_id,
      confirmed: true,
      space: "fishing",
    }},
  );
  assert.equal(invalid.ok(), false, "an invalid accumulation space must be rejected");

  view = await api("/api/decision", {
    decision_id: view.decision.decision_id,
    confirmed: true,
    space: chosen.space,
  });
  const after = view.public.players[0];
  const key = chosen.good.toLowerCase();
  assert.equal(after.supply[key], before.supply[key] + 1,
    "accepting grants one unit of the chosen building resource");
  assert.equal(view.public.accumulations[chosen.space] ?? 0, beforePile - 1,
    "accepting removes one resource from the chosen accumulation space");
  assert.equal(view.decision, null);
  await saveReload(ctx, saved => {
    assert.equal(saved.public.players[0].supply[key], after.supply[key]);
    assert.equal(saved.public.accumulations[chosen.space] ?? 0, beforePile - 1);
  });
});
