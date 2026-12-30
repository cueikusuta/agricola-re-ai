"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, finishHarvestApi, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A130: Mummy's Boy lets the 3rd person reuse the 2nd person's space once per round", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A130", {wood: 16, reed: 8, food: 30});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["A130", "E2E_SETUP_A130"],
    definitions: {E2E_SETUP_A130: setup},
  });
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A130");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A130");
  assert.ok(view.public.players[0].played_cards.includes("A130"));

  view = await drive(api, view,
    v => v.legal.includes("farm_expansion") && !v.decision
      && v.public.players[0].supply.wood >= 5 && v.public.players[0].supply.reed >= 2,
    v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(item => item.tile === "Empty");
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [cell], stables: []}}});
  view = await drive(api, view, v => v.legal.includes("family_growth_with_room") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {space: "family_growth_with_room", detail: "None"});
  assert.equal(view.public.players[0].family, 3, "the family grows to 3");

  for (let guard = 0; guard < 240 && !view.public.finished; guard++) {
    if (view.harvest) { view = await finishHarvestApi(api, view); continue; }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    if (view.public.round >= 10 && view.public.workers_placed[0] === 0
      && view.public.work_quota[0] === 3) break;
    const action = idleAction(view);
    assert.ok(action, `no legal action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(view.public.round >= 10, "a non-harvest round with the grown family starts");
  assert.equal(view.public.work_quota[0], 3, "three workers are available this round");
  await reload();

  await ctx.openSpace("fishing");
  const first = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(first.ok, true, first.text);
  await ctx.openSpace("day_laborer");
  const second = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(second.ok, true, second.text);
  const foodBeforeReuse = second.view.public.players[0].supply.food;
  assert.ok(second.view.legal.includes("day_laborer"),
    "the 2nd person's Day Laborer space is offered again for the 3rd person");
  await ctx.openSpace("day_laborer");
  const third = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(third.ok, true, third.text);
  assert.equal(third.view.public.players[0].supply.food, foodBeforeReuse + 2,
    "reusing Day Laborer grants the normal 2 food");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A130"));
    assert.equal(loaded.public.players[0].supply.food, third.view.public.players[0].supply.food);
  });
  assert.deepEqual(errors, []);
});
