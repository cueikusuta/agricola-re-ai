"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

// B081 手引き車: before each work phase the owner may take 1 building
// resource from at most 1 accumulation space that holds at least
// 6 wood / 5 clay / 4 reed / 4 stone. The Web offers that take as a choice.
test("B081: Handcart offers the optional threshold accumulation take before the work phase", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B081", {wood: 3, food: 24});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B081", "E2E_SETUP_B081"],
    definitions: {E2E_SETUP_B081: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B081");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  view = await playMinor(ctx, "B081");
  assert.ok(view.public.players[0].played_cards.includes("B081"));

  const choose = v => {
    const space = ["day_laborer", "grain_seeds", "fishing", "meeting_place"].find(id => v.legal.includes(id));
    return space ? [space, "None"] : null;
  };
  let taken = null;
  for (let step = 0; step < 200 && !taken; step++) {
    if (view.harvest) {
      view = await finishHarvest(api, view);
      continue;
    }
    if (view.public.finished) break;
    if (view.decision) {
      assert.equal(view.decision.type, "b081_accumulation_take");
      assert.ok(view.decision.options.length >= 1, "at least one qualifying space is offered");
      const option = view.decision.options[0];
      assert.ok(option.amount === 1);
      const before = view.public.players[0].supply[option.good] ?? 0;
      const beforeAcc = view.public.accumulations?.[option.space] ?? 0;
      await ctx.reload();
      const response = await ctx.uiPost("/api/decision",
        () => ctx.page.locator(`#b081Take_${option.space}`).click());
      assert.equal(response.ok, true, response.text);
      view = response.view;
      assert.equal(view.public.players[0].supply[option.good], before + 1,
        `the chosen ${option.good} is taken`);
      assert.ok((view.public.accumulations?.[option.space] ?? 0) < beforeAcc,
        "the taken resource was removed from the accumulation space");
      taken = option;
      break;
    }
    const action = choose(view);
    assert.ok(action, `no action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.ok(taken, "an accumulation space reached the take threshold and offered the choice");
  assert.deepEqual(errors, []);
});
