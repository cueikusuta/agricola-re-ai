"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, loadSaveText, playOccupation, safe, saveReload, start,
} = require("./support/verify-batch7.cjs");

// Scope: owner accept and decline of the ordinary after-worker offer. The
// actor/card-child ordering before A159 (issue #3957) and the other players'
// offer ordering are not covered by this browser test.
test("A159: Joiner of the Sea offers the owner 1 wood for 2/3 food when a rival uses Fishing or Reed Bank", {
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
  let decision = null;
  for (let step = 0; step < 400 && !decision; step++) {
    if (view.decision) { decision = view.decision; break; }
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (view.public.finished) break;
    const action = safe(view);
    const space = action?.[0] ?? view.legal.find(id => id !== "fishing" && id !== "reed_bank" && id !== "pig_market");
    assert.ok(space, `no legal action at round ${view.public.round}`);
    view = await api("/api/play", {space, detail: "None"});
    if (view.decision) decision = view.decision;
  }
  assert.ok(decision, "the owner is asked when a rival uses Fishing or Reed Bank");
  assert.equal(decision.type, "a159_joiner_of_the_sea");
  const actor = decision.actor;
  assert.notEqual(actor, 0, "the offer follows another seat's placement");
  assert.ok(["fishing", "reed_bank"].includes(decision.space), `unexpected space ${decision.space}`);
  const expectedReward = decision.space === "fishing" ? 2 : 3;
  assert.equal(decision.food, expectedReward, `printed reward for ${decision.space}`);

  const ownerWood = view.public.players[0].supply.wood;
  const ownerFood = view.public.players[0].supply.food;
  const actorWood = view.public.players[actor].supply.wood;
  assert.ok(ownerWood >= 1, "the owner can pay the 1 wood");

  const saved = await api("/api/save", {});
  await ctx.reload();
  let response = await (async () => {
    const [res] = await Promise.all([
      page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
      page.locator("#a159Choice_false").click(),
    ]);
    return res;
  })();
  assert.equal(response.ok(), true, await response.text());
  let declined = await response.json();
  assert.equal(declined.public.players[0].supply.wood, ownerWood, "declining keeps the owner's wood");
  assert.equal(declined.public.players[0].supply.food, ownerFood, "declining keeps the owner's food");
  assert.equal(declined.public.players[actor].supply.wood, actorWood, "declining gives the actor nothing");

  await loadSaveText(ctx, saved.save_text);
  response = await (async () => {
    const [res] = await Promise.all([
      page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
      page.locator("#a159Choice_true").click(),
    ]);
    return res;
  })();
  assert.equal(response.ok(), true, await response.text());
  view = await response.json();
  assert.equal(view.public.players[0].supply.wood, ownerWood - 1, "the owner hands over 1 wood");
  assert.equal(view.public.players[0].supply.food, ownerFood + expectedReward, `the owner gains ${expectedReward} food`);
  assert.equal(view.public.players[actor].supply.wood, actorWood + 1, "the acting player receives the wood");

  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.wood, ownerWood - 1);
    assert.equal(loaded.public.players[0].supply.food, ownerFood + expectedReward);
  });
  assert.deepEqual(errors, []);
});
