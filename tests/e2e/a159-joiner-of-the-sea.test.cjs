"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, safe, saveReload, start,
} = require("./support/verify-batch7.cjs");

test("A159: Joiner of the Sea lets the owner hand 1 wood for 2/3 food when a rival uses Fishing or Reed Bank", {
  timeout: 240000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["A159"],
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "A159");
  assert.ok(view.public.players[0].played_cards.includes("A159"));

  // Keep 1 wood in supply (A159 only offers the exchange when the owner can pay),
  // then let the CPU seats act until one of them uses Fishing or Reed Bank.
  const woodSpaces = ["forest", "copse", "grove"];
  let decision = null;
  for (let step = 0; step < 400 && !decision; step++) {
    if (view.decision) { decision = view.decision; break; }
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (view.public.finished) break;
    const owner = view.public.players[0];
    const woodSpace = woodSpaces.find(id => view.legal.includes(id));
    let action;
    if (owner.supply.wood === 0 && woodSpace && view.public.workers_placed[0] === 0) action = woodSpace;
    else if (owner.supply.wood === 0 && woodSpace) action = woodSpace;
    else action = safe(view)?.[0] ?? "day_laborer";
    const space = view.legal.includes(action) ? action : view.legal.find(id => id !== "fishing" && id !== "reed_bank");
    assert.ok(space, `no legal action at round ${view.public.round}`);
    view = await api("/api/play", {space, detail: "None"});
    if (view.decision) decision = view.decision;
  }
  assert.ok(decision, "the owner is asked when a rival uses Fishing or Reed Bank");
  assert.equal(decision.type, "a159_joiner_of_the_sea");
  const reward = decision.food;
  const actor = decision.actor;
  const ownerWood = view.public.players[0].supply.wood;
  const ownerFood = view.public.players[0].supply.food;
  const actorWood = view.public.players[actor].supply.wood;

  await ctx.reload();
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
    page.locator("#a159Choice_true").click(),
  ]);
  assert.equal(response.ok(), true, await response.text());
  view = await response.json();
  assert.equal(view.public.players[0].supply.wood, ownerWood - 1, "the owner hands over 1 wood");
  assert.equal(view.public.players[0].supply.food, ownerFood + reward, `the owner gains ${reward} food`);
  assert.equal(view.public.players[actor].supply.wood, actorWood + 1, "the acting player receives the wood");

  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.wood, ownerWood - 1);
    assert.equal(loaded.public.players[0].supply.food, ownerFood + reward);
  });
  assert.deepEqual(errors, []);
});
