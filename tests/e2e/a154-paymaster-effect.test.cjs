"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  FEED, finishHarvest, loadSaveText, playOccupationWhenReady, safe, saveReload, start,
} = require("./support/verify-batch7.cjs");
const {BASE} = require("./support/web-card-batch.cjs");

// Canonical A154 definition for a controlled supplemental test deal. The
// normal implemented pool still holds A154 out (tests/e2e/a154-paymaster.test.cjs
// pins that hold); this test exercises the printed effect through the real
// Web view/decision/settlement path on a legally dealt four-player game.
const A154 = {
  id: "A154",
  kind: "occupation",
  cost: [],
  points: 0,
  effects: [{OtherPlayerInterruptCard: {kind: "a154_quartermaster"}}],
};

const A154_SPACES = new Set(["fishing", "traveling_players"]);

async function nextDecision(api, view, maxSteps = 400) {
  let current = view;
  for (let step = 0; step < maxSteps; step++) {
    if (current.decision) return {current, decision: current.decision};
    if (current.harvest) {
      current = await finishHarvest(api, current);
      continue;
    }
    assert.equal(current.public.finished, false, "game finished before an A154 offer");
    // Keep the grain cost affordable and food available for feeding.
    const choice = (current.public.players[0].supply.grain < 2 && current.legal.includes("grain_seeds")
      ? ["grain_seeds", "None"]
      : (current.public.players[0].supply.food < 4 && current.legal.includes("day_laborer")
        ? ["day_laborer", "None"]
        : safe(current)));
    const space = choice?.[0] ?? current.legal.find(id => !A154_SPACES.has(id));
    assert.ok(space, `no legal action at round ${current.public.round}`);
    current = await api("/api/play", {space, detail: "None"});
  }
  throw new Error("no A154 decision appeared within the step limit");
}

test("A154: Paymaster offers the owner 1 grain for 1 bonus point on a rival's food accumulation space", {
  timeout: 240000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["A154"],
    definitions: {A154},
  });
  const {api, errors, page} = ctx;
  assert.ok(ctx.view.card_definitions.some(card => card.id === "A154"));

  // Gain at least 3 grain first, then play A154 through the normal Web UI.
  // The deal draws the start player from the seed, so rivals may move before
  // the owner and take Grain Seeds in round 1; keep taking it whenever it is
  // legal until the owner actually holds 3 grain: 1 to pay the Paymaster
  // offer plus up to 2 for the staged final-work harvest feeding (2 family
  // members; SAFE_SPACES gain no food, so the FEED plan eats stored grain).
  // Test-design note: the earlier 1-grain budget left nothing for that
  // feeding, so the staged harvest consumed the payment grain.
  let view = ctx.view;
  for (let step = 0; view.public.players[0].supply.grain < 3; step++) {
    assert.ok(step < 600, "the owner could not secure 3 grain before playing A154");
    assert.ok(!view.decision,
      `unexpected decision ${view.decision?.type} before A154 is played`);
    if (view.harvest) {
      view = await finishHarvest(api, view);
      continue;
    }
    const grainStep = view.legal.includes("grain_seeds")
      ? ["grain_seeds", "None"]
      : safe(view);
    assert.ok(grainStep, "no legal action while securing 1 grain");
    view = await api("/api/play", {space: grainStep[0], detail: grainStep[1] ?? "None"});
  }
  view = await playOccupationWhenReady(ctx, view, "A154", safe);
  // The canonical Web path stages the round's final work together with the
  // following harvest: the session view keeps pre-work state (`public` and
  // `hand` always render the unstaged game) and the played card becomes
  // visible only after the staged harvest is answered. Drive that staged
  // sequence before reading the played card.
  for (let step = 0; step < 6 && !view.public.players[0].played_cards.includes("A154"); step++) {
    assert.ok(view.harvest, "the staged final work vanished without a harvest to answer");
    view = await finishHarvest(api, view);
  }
  assert.ok(view.public.players[0].played_cards.includes("A154"));
  assert.ok(view.public.players[0].supply.grain >= 1, "the owner can pay 1 grain");

  const found = await nextDecision(api, view);
  view = found.current;
  const decision = found.decision;
  assert.equal(decision.type, "a154_paymaster", `unexpected decision ${decision.type}`);
  assert.equal(decision.source_card, "A154");
  assert.equal(decision.player, 0);
  assert.notEqual(decision.actor, 0, "the offer follows another seat's placement");
  assert.ok(A154_SPACES.has(decision.space), `unexpected trigger space ${decision.space}`);
  assert.equal(decision.grain, 1);
  assert.equal(decision.points, 1);

  const actor = decision.actor;
  const ownerGrain = view.public.players[0].supply.grain;
  // bonus_points is skipped by the canonical JSON serializer while it is 0
  // (src/model.rs skip_serializing_if = "Player::bonus_points_is_zero"), so
  // every read in this test follows the repo-wide `?? 0` convention used by
  // the other Web E2E tests (a034/a035/a062/c034/d101/e039/...).
  const ownerPoints = view.public.players[0].bonus_points ?? 0;
  const actorGrain = view.public.players[actor].supply.grain;
  const actorFood = view.public.players[actor].supply.food;

  // Save → reload → canonical view and renderer show the owner's buttons.
  const saved = await api("/api/save", {});
  await ctx.reload();
  assert.equal(await page.locator("#a154Choice_true").count(), 1, "accept button is rendered");
  assert.equal(await page.locator("#a154Choice_false").count(), 1, "decline button is rendered");
  assert.match(await page.locator("#notice").textContent(), /主計官/);

  // Reject a wrong decision id and a malformed answer without mutating state.
  const id = decision.decision_id;
  for (const bad of [
    {decision_id: id + 1, accept: true},
    {decision_id: id, accept: "true"},
    {decision_id: id, cancel: true},
  ]) {
    const response = await page.request.post(new URL("/api/decision", BASE).href, {data: bad});
    assert.equal(response.ok(), false, `invalid answer must be rejected: ${JSON.stringify(bad)}`);
  }

  // Decline through the rendered Web button: no grain, no point.
  const declineResponse = await (async () => {
    const [res] = await Promise.all([
      page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
      page.locator("#a154Choice_false").click(),
    ]);
    return res;
  })();
  assert.equal(declineResponse.ok(), true, await declineResponse.text());
  const declined = await declineResponse.json();
  assert.equal(declined.public.players[0].supply.grain, ownerGrain);
  assert.equal(declined.public.players[0].bonus_points ?? 0, ownerPoints);
  assert.equal(declined.public.players[actor].supply.grain, actorGrain);

  // Restore the exact saved decision and accept through the rendered Web button.
  await loadSaveText(ctx, saved.save_text);
  const acceptResponse = await (async () => {
    const [res] = await Promise.all([
      page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
      page.locator("#a154Choice_true").click(),
    ]);
    return res;
  })();
  assert.equal(acceptResponse.ok(), true, await acceptResponse.text());
  const accepted = await acceptResponse.json();
  assert.equal(accepted.public.players[0].supply.grain, ownerGrain - 1, "owner pays 1 grain");
  assert.equal(accepted.public.players[actor].supply.grain, actorGrain + 1, "actor receives 1 grain");
  assert.equal(accepted.public.players[0].bonus_points ?? 0, ownerPoints + 1, "owner scores 1 point");
  assert.equal(accepted.public.players[actor].supply.food, actorFood,
    "the space's own food reward is collected independently of the grain gift");

  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.grain, ownerGrain - 1);
    assert.equal(loaded.public.players[0].bonus_points ?? 0, ownerPoints + 1);
  });

  // A subsequent rival food-accumulation use offers the choice again
  // (frequency: every_use); decline it and confirm zero deltas.
  const second = await nextDecision(api, accepted);
  assert.equal(second.decision.type, "a154_paymaster");
  const secondActor = second.decision.actor;
  const beforeGrain = second.current.public.players[0].supply.grain;
  const beforePoints = second.current.public.players[0].bonus_points ?? 0;
  const beforeActorGrain = second.current.public.players[secondActor].supply.grain;
  await ctx.reload();
  const secondResponse = await (async () => {
    const [res] = await Promise.all([
      page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
      page.locator("#a154Choice_false").click(),
    ]);
    return res;
  })();
  assert.equal(secondResponse.ok(), true, await secondResponse.text());
  const declinedAgain = await secondResponse.json();
  assert.equal(declinedAgain.public.players[0].supply.grain, beforeGrain);
  assert.equal(declinedAgain.public.players[0].bonus_points ?? 0, beforePoints);
  assert.equal(declinedAgain.public.players[secondActor].supply.grain, beforeActorGrain);

  assert.deepEqual(errors, []);
});
