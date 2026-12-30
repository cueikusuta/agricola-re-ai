"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch21.cjs");

const owner = view => view.public.players[0];

// D140 大口たたき (Loudmouth): taking 4 or more building resources (or 4+
// animals) from an accumulation space grants 1 food.
test("D140: taking 4 wood from an accumulation space grants 1 food", {
  timeout: 400000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D140", {wood: 25});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["D140", "E2E_SETUP_D140"],
    definitions: {E2E_SETUP_D140: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D140"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D140");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D140") && !v.decision && !v.harvest,
    idle, 600);
  view = await playOccupation(ctx, "D140");
  assert.ok(owner(view).played_cards.includes("D140"));

  const targets = ["forest", "copse", "grove", "clay_pit", "reed_bank", "western_quarry", "eastern_quarry"];
  for (let step = 0; step < 800 && !view.public.finished; step++) {
    assert.equal(view.decision, null);
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (view.public.active_player === 0) {
      const acc = view.public.accumulations ?? {};
      const space = targets.find(id => {
        if (!view.legal.includes(id)) return false;
        if (id === "clay_pit") return (acc.clay_pit ?? 0) >= 4;
        if (id === "reed_bank") return (acc.reed_bank ?? 0) >= 4;
        if (id === "western_quarry" || id === "eastern_quarry") return (acc.stone ?? 0) >= 4;
        return (acc[id] ?? 0) >= 4;
      });
      if (space) {
        const before = owner(view).supply.food;
        const taken = space === "clay_pit" ? acc.clay_pit
          : space === "reed_bank" ? acc.reed_bank
            : (acc[space] ?? 0);
        assert.ok(taken >= 4);
        view = await api("/api/play", {space, detail: "None"});
        assert.equal(owner(view).supply.food - before, 1,
          "taking 4 building resources from an accumulation space grants 1 food");
        await saveReload(ctx, loaded => {
          assert.ok(loaded.public.players[0].played_cards.includes("D140"));
          assert.equal(loaded.public.players[0].supply.food, owner(view).supply.food);
        });
        assert.deepEqual(errors, []);
        return;
      }
    }
    const action = idle(view);
    assert.ok(action, `no filler action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.fail("no accumulation space with 4+ building resources was reached");
});
