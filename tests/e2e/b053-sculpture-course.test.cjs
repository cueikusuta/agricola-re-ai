"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

async function openExchangeOffer(t) {
  const setup = setupOccupation("E2E_SETUP_B053", {grain: 2, wood: 4, stone: 3, food: 5});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B053", "E2E_SETUP_B053"],
    definitions: {E2E_SETUP_B053: setup},
  });
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B053");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  assert.ok(![4, 7, 9, 11, 13, 14].includes(view.public.round),
    `B053 is played in a non-harvest round (round ${view.public.round})`);
  view = await playMinor(ctx, "B053");
  assert.ok(view.public.players[0].played_cards.includes("B053"));
  assert.equal(view.public.players[0].supply.grain, 1, "pays 1 grain");

  const round = view.public.round;
  const quiet = ["clay_pit", "reed_bank", "hollow", "forest", "copse", "grove", "meeting_place"];
  let before = null;
  let current = view;
  for (let step = 0; step < 30 && current.public.round === round && !current.decision; step++) {
    const space = quiet.find(id => current.legal.includes(id));
    assert.ok(space, `no quiet action left at round ${round}`);
    const supply = current.public.players[0].supply;
    before = {food: supply.food, stone: supply.stone, wood: supply.wood};
    current = await api("/api/play", {space, detail: "None"});
  }
  assert.equal(current.decision?.type, "returning_home_decision",
    "the optional exchange decision is offered at the round end");
  assert.equal(current.decision?.source_card, "B053");
  assert.equal(current.decision?.player, 0);
  const options = current.decision?.options ?? [];
  assert.ok(options.some(option => option.label.includes("石材")),
    `the stone exchange is listed: ${JSON.stringify(options)}`);
  assert.ok(options.some(option => option.label.includes("木材")),
    `the wood exchange is listed: ${JSON.stringify(options)}`);
  const after = current.public.players[0].supply;
  assert.equal(after.stone, before.stone, "no stone leaves the supply before the owner chooses");
  assert.equal(after.wood, before.wood, "no wood leaves the supply before the owner chooses");
  assert.equal(after.food, before.food, "no food arrives before the owner chooses");
  return {ctx, view: current, before, options};
}

test("B053: Sculpture Course offers an optional stone/wood exchange at the end of a non-harvest round", {
  timeout: 180000,
}, async t => {
  const {ctx, before, options} = await openExchangeOffer(t);
  const {page, errors} = ctx;
  const index = options.findIndex(option => option.label.includes("石材"));
  await ctx.reload();
  const accepted = await ctx.uiPost("/api/decision", () =>
    page.getByRole("button", {name: options[index].label, exact: true}).click());
  assert.equal(accepted.ok, true, accepted.text);
  const after = accepted.view.public.players[0].supply;
  assert.equal(after.stone, before.stone - 1, "1 stone leaves the supply");
  assert.equal(after.food, before.food + 4, "4 food arrives");
  assert.equal(after.wood, before.wood, "wood is untouched");
  assert.deepEqual(errors, []);
});

test("B053: declining the optional exchange leaves every resource unchanged", {
  timeout: 180000,
}, async t => {
  const {ctx, before} = await openExchangeOffer(t);
  const {page, errors} = ctx;
  await ctx.reload();
  const declined = await ctx.uiPost("/api/decision", () =>
    page.getByRole("button", {name: "辞退する", exact: true}).click());
  assert.equal(declined.ok, true, declined.text);
  const after = declined.view.public.players[0].supply;
  assert.equal(after.stone, before.stone, "declining keeps the stone");
  assert.equal(after.wood, before.wood, "declining keeps the wood");
  assert.equal(after.food, before.food, "declining gains no food");
  assert.deepEqual(errors, []);
});
