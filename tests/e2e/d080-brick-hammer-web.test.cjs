"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start} =
  require("./support/verify-batch7.cjs");

const owner = v => v.public.players[0];
const ready = (v, s) => v.public.active_player === 0 && v.public.workers_placed[0] === 0 &&
  v.legal.includes(s) && !v.harvest && !v.decision;
const quiet = v => {
  const id = ["forest", "clay_pit", "reed_bank", "grain_seeds", "day_laborer", "fishing"]
    .find(s => v.legal.includes(s));
  return id ? [id, "None"] : null;
};
async function replay(ctx, view) {
  const before = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.ok(before.game.log.integrity_hash);
  await saveReload(ctx, v => assert.deepEqual(v.public, view.public));
  const after = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.equal(after.game.log.integrity_hash, before.game.log.integrity_hash);
}
async function setup(t, cards) {
  const id = "E2E_SETUP_D080";
  const ctx = await start(t, {players: 2, cardIds: ["D080", id, ...cards],
    definitions: {[id]: setupOccupation(id, {wood: 10, clay: 20, stone: 10, food: 30})}});
  const view = await driveUntil(ctx.api, ctx.view, v => ready(v, "lessons"), quiet);
  return {ctx, view: await playOccupation(ctx, id)};
}
async function explicitMinor(ctx, view, card, option) {
  view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place"), quiet);
  const before = {...owner(view).supply};
  const meetingFood = view.public.accumulations.meeting_place ?? 0;
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await ctx.page.locator("#minor").selectOption(card);
  const picker = ctx.page.locator("#coopPayment");
  assert.equal(await picker.isVisible(), true,
    card + " must expose the printed payment choice even when both branches are affordable");
  await picker.selectOption(String(option));
  const [request, result] = await Promise.all([
    ctx.page.waitForRequest(r => new URL(r.url()).pathname === "/api/play" && r.method() === "POST"),
    ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click()),
  ]);
  assert.equal(result.ok, true, result.text);
  assert.ok(owner(result.view).played_cards.includes(card));
  return {view: result.view, before, meetingFood, payload: request.postDataJSON()};
}

for (const option of [0,1]) {
  test("D080: owner can explicitly choose " + (option === 0 ? "wood" : "food") +
    " while both are affordable; no self-trigger; canonical replay", {timeout: 240000}, async t => {
    const {ctx, view} = await setup(t, []);
    const paid = await explicitMinor(ctx, view, "D080", option);
    assert.ok(paid.before.wood >= 1 && paid.before.food >= 1);
    assert.deepEqual(paid.payload.detail, {PlayMinorCostOption: {card_id: "D080", cost_option: option}});
    const after = owner(paid.view).supply;
    assert.equal(after.wood, paid.before.wood - Number(option === 0));
    assert.equal(after.food, paid.before.food + paid.meetingFood - Number(option === 1));
    assert.equal(after.stone, paid.before.stone, "own printed cost contains no clay");
    await replay(ctx, paid.view);
    assert.deepEqual(ctx.errors, []);
  });
}

test("D080: actual printed clay 1/2 threshold, stone-paid A064 branch, and two real major improvements", {
  timeout: 360000,
}, async t => {
  const {ctx, view: initial} = await setup(t, ["C061", "C062", "A064"]);
  const started = await explicitMinor(ctx, initial, "D080", 0);
  let view = started.view;
  for (const [card, clay, bonus] of [["C061", 1, 0], ["C062", 2, 1]]) {
    view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place"), quiet);
    const before = {...owner(view).supply};
    view = await playMinor(ctx, card);
    assert.ok(owner(view).played_cards.includes(card));
    assert.equal(owner(view).supply.clay, before.clay - clay, "actual fixed printed cost");
    assert.equal(owner(view).supply.stone, before.stone + bonus, "printed clay threshold");
    await replay(ctx, view);
  }

  // A064's printed cost includes the four-clay branch but we explicitly pay
  // wood + stone instead. A paid-clay interpretation would miss this stone.
  const alternative = await explicitMinor(ctx, view, "A064", 1);
  view = alternative.view;
  assert.equal(owner(view).supply.wood, alternative.before.wood - 1);
  assert.equal(owner(view).supply.clay, alternative.before.clay);
  assert.equal(owner(view).supply.stone, alternative.before.stone - 2 + 1);
  await replay(ctx, view);

  for (const [id, clay, stone, bonus] of [["fireplace2", 2, 0, 1], ["stone_oven", 1, 3, 0]]) {
    view = await driveUntil(ctx.api, view, v => ready(v, "major_improvement") &&
      v.public.improvement_market.includes(id), quiet);
    const before = {...owner(view).supply};
    await ctx.reload();
    await ctx.openSpace("major_improvement");
    await ctx.page.locator("#buyKind").selectOption("major");
    await ctx.page.locator("#buy").selectOption(id);
    const bought = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
    assert.equal(bought.ok, true, bought.text);
    view = bought.view;
    assert.ok(owner(view).improvements.includes(id));
    assert.equal(owner(view).supply.clay, before.clay - clay);
    assert.equal(owner(view).supply.stone, before.stone - stone + bonus);
    await replay(ctx, view);
  }
  assert.deepEqual(ctx.errors, []);
});

for (const accept of [true, false]) {
  test("D080 typed food payment preserves E054 after-minor choice " + (accept ? "accept" : "decline"),
    {timeout: 240000}, async t => {
    const {ctx, view: initial} = await setup(t, ["E054"]);
    let view = await driveUntil(ctx.api, initial, v => ready(v, "meeting_place"), quiet);
    view = await playMinor(ctx, "E054");
    assert.ok(owner(view).played_cards.includes("E054"));
    const paid = await explicitMinor(ctx, view, "D080", 1);
    assert.deepEqual(paid.payload.detail,
      {PlayMinorCostOption: {card_id: "D080", cost_option: 1}});
    assert.equal(paid.view.decision?.source_card, "E054");
    assert.equal(paid.view.decision?.type, "spend_resource");
    const before = {...owner(paid.view).supply};
    const answer = await ctx.uiPost("/api/decision", () =>
      ctx.page.locator(accept ? "#spendResourceOption_0" : "#spendResourceDecline").click());
    assert.equal(answer.ok, true, answer.text);
    view = answer.view;
    assert.equal(owner(view).supply.wood, before.wood - Number(accept));
    assert.equal(owner(view).supply.food, before.food + 3 * Number(accept));
    await replay(ctx, view);
    assert.deepEqual(ctx.errors, []);
  });
}
