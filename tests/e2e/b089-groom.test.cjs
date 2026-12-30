"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");
const {readGame} = require("./support/verify-batch10.cjs");

// B089 馬手: gains 1 wood on play, then in a stone house at each round start
// the owner may build 1 stable for 1 wood. The Web offers that choice.
test("B089: Groom gains 1 wood on play, then offers the optional stone-house stable in the browser", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B089", {wood: 8, clay: 4, reed: 8, stone: 6, food: 30});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B089", "E2E_SETUP_B089"],
    definitions: {E2E_SETUP_B089: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B089");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  const beforePlay = view.public.players[0];
  view = await playOccupation(ctx, "B089", "lessons");
  assert.ok(view.public.players[0].played_cards.includes("B089"));
  assert.equal(view.public.players[0].supply.wood, beforePlay.supply.wood + 1,
    "Groom immediately gains 1 wood when played");

  const renovate = {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}};
  for (const expectedHouse of ["clay", "stone"]) {
    view = await driveUntil(api, view,
      v => v.legal.includes("house_redevelopment") && v.public.workers_placed[0] === 0 &&
        !v.decision && !v.harvest, safe, 500);
    view = await api("/api/play", {space: "house_redevelopment", detail: renovate});
    assert.equal(view.public.players[0].house, expectedHouse, `renovated to a ${expectedHouse} house`);
  }
  const beforeRound = await readGame(ctx);
  const stablesBefore = beforeRound.public.players[0].farm.filter(cell => cell.stable).length;
  let offered = false;
  for (let step = 0; step < 500 && !offered; step++) {
    if (view.harvest) {
      view = await finishHarvest(api, view);
      continue;
    }
    if (view.decision) {
      assert.equal(view.decision.type, "b089_stable_build");
      offered = true;
      break;
    }
    if (view.public.finished) break;
    const action = safe(view);
    assert.ok(action, `no action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.ok(offered, "the printed optional stone-house stable build is offered as a choice");
  const woodCost = view.decision.wood_cost;
  const cells = view.decision.cells;
  assert.ok(Array.isArray(cells) && cells.length >= 2,
    "the browser lists the legal stable sites");
  const chosen = cells[cells.length - 1];
  const pending = await readGame(ctx);
  assert.equal(pending.public.players[0].farm.filter(cell => cell.stable).length, stablesBefore,
    "no stable is built automatically at the stone-house round start");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.decision?.type, "b089_stable_build");
  });
  assert.equal(await ctx.page.locator(`#b089Build_${chosen}`).isVisible(), true,
    "the browser offers the optional stable build on each legal site");
  const accepted = await ctx.uiPost("/api/decision", () => ctx.page.locator(`#b089Build_${chosen}`).click());
  assert.equal(accepted.ok, true, accepted.text);
  const afterRound = await readGame(ctx);
  const stablesAfter = afterRound.public.players[0].farm.filter(cell => cell.stable).length;
  assert.equal(stablesAfter, stablesBefore + 1, "exactly one stable is built");
  assert.equal(afterRound.public.players[0].farm[chosen].stable, true,
    "the chosen site receives the stable");
  assert.equal(afterRound.public.players[0].farm[cells[0]].stable, false,
    "the other offered site stays free");
  assert.equal(afterRound.public.players[0].supply.wood,
    pending.public.players[0].supply.wood - woodCost, "the printed wood cost is paid");
  assert.deepEqual(errors, []);
});
