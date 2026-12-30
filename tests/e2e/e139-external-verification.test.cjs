"use strict";

// E139 ウサギ飼い (Bunny Breeder) external Web verification.
// Spec: data/bga-card-specs/E139.json. On play before round 14, choose one
// future round (current < target <= 14) and place (target - current) food on
// it; receive that food at the start of the chosen round. In round 14 there is
// no future round, so the card is a no-op and no choice is offered.
// The fixture uses the real E139 card definition dealt through /api/new plus
// the standard batch helper occupation E2E_SETUP_E139 played through the
// normal Web UI for feeding supplies.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch12.cjs");
// loadSaveText is exported by verify-batch2 (batch11/12 do not re-export it).
const {loadSaveText} = require("./support/verify-batch2.cjs");

const setupCard = () => setupOccupation("E2E_SETUP_E139", {food: 20, wood: 4, clay: 4});

async function saveText(ctx) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  return saved.save_text;
}

// Save -> load -> replay via the real Web endpoints; the exported save must be
// byte-identical after the server replays the event log.
async function saveAndReplay(ctx) {
  const before = await saveText(ctx);
  const loaded = await loadSaveText(ctx, before);
  const after = await saveText(ctx);
  assert.equal(after, before, "save -> reload -> replay must produce the identical save");
  return loaded;
}

// The Web view omits round_space_deliveries entirely when empty.
const deliveriesOf = player => player.round_space_deliveries ?? {};

async function stepToRound(api, view, target, maxSteps = 160) {
  let current = view;
  for (let step = 0; step < maxSteps; step++) {
    if (current.harvest) {
      current = await finishHarvest(api, current);
      continue;
    }
    assert.ok(!current.decision, `unexpected decision ${current.decision?.type} before round ${target}`);
    if (current.public.round >= target && !current.harvest) return current;
    const action = safe(current);
    assert.ok(action, `no idle action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1]});
  }
  throw new Error(`did not reach round ${target}`);
}

async function openLessonsAndSelect(ctx, cardId) {
  await ctx.reload();
  await ctx.openSpace("lessons");
  await ctx.page.locator("#occupation").selectOption(cardId);
}

async function invalidPlay(ctx, detail) {
  const before = await saveText(ctx);
  const response = await ctx.page.request.post(new URL("/api/play", ctx.page.url()).href, {
    headers: {"content-type": "application/json"},
    data: {space: "lessons", detail},
  });
  const text = await response.text();
  assert.equal(response.ok(), false, `invalid E139 detail must be rejected: ${JSON.stringify(detail)} -> ${text}`);
  assert.equal(await saveText(ctx), before,
    `rejected detail ${JSON.stringify(detail)} must leave the game state unchanged`);
}

test("E139: normal Web play in R4 choosing R7 reserves 3 food, collected only at R7 start, with save/replay", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E139", "E2E_SETUP_E139"],
    definitions: {E2E_SETUP_E139: setupCard()},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_E139");
  view = await driveUntil(api, view,
    v => v.public.round === 4 && v.legal.includes("lessons") &&
      v.public.workers_placed[0] === 0 && v.public.active_player === 0 && !v.decision && !v.harvest,
    safe, 400);
  assert.ok(view.hand.includes("E139"), "E139 must be in the human hand in round 4");
  assert.equal(view.public.round, 4);

  // Save/restore comparison before the choice.
  const preChoice = await saveAndReplay(ctx);
  assert.equal(preChoice.public.round, 4);
  assert.ok(preChoice.hand.includes("E139"));

  await openLessonsAndSelect(ctx, "E139");
  const roundPicker = page.locator("#e139Round");
  assert.equal(await roundPicker.isVisible(), true,
    "the Web UI must offer E139's future-round choice when E139 is selected");
  const offered = await roundPicker.locator("option").evaluateAll(options =>
    options.map(option => Number(option.value)));
  assert.deepEqual(offered, [5, 6, 7, 8, 9, 10, 11, 12, 13, 14],
    "only future rounds through 14 may be offered; current, past and 15+ must be absent");

  // Invalid selections are atomic: no card played, no delivery, no food change.
  await invalidPlay(ctx, {PlayOccupationWithRoundSpaces: {card_id: "E139", rounds: [4]}});
  await invalidPlay(ctx, {PlayOccupationWithRoundSpaces: {card_id: "E139", rounds: [3]}});
  await invalidPlay(ctx, {PlayOccupationWithRoundSpaces: {card_id: "E139", rounds: [15]}});
  await invalidPlay(ctx, {PlayOccupationWithRoundSpaces: {card_id: "E139", rounds: []}});
  await invalidPlay(ctx, {PlayOccupationWithRoundSpaces: {card_id: "E139", rounds: [5, 7]}});
  await invalidPlay(ctx, {PlayOccupation: {card_id: "E139"}});

  // R4 -> R7 = 3 food, chosen through the normal browser UI.
  const foodBefore = (await saveAndReplay(ctx)).public.players[0].supply.food;
  await openLessonsAndSelect(ctx, "E139");
  await page.locator("#e139Round").selectOption("7");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  view = played.view;
  assert.ok(view.public.players[0].played_cards.includes("E139"), "E139 stays in the played area");
  // E139 is the second occupation played at Lessons, so the 1-food Lessons
  // fee is due; the reservation itself gains nothing at play time.
  assert.equal(view.public.players[0].supply.food, foodBefore - 1,
    "only the 1-food Lessons fee is paid; no food is gained at play time");
  const deliveries = deliveriesOf(view.public.players[0]);
  assert.equal(Object.keys(deliveries).length, 1, "only the chosen round gets a delivery");
  assert.deepEqual(deliveries["7"], [
    {card_id: "E139", payload: {good: {good: "food", amount: 3}}},
  ]);
  assert.deepEqual(deliveriesOf(view.public.players[1]), {},
    "the other player receives no delivery");

  // Save/restore comparison with the reservation pending.
  const reserved = await saveAndReplay(ctx);
  assert.deepEqual(deliveriesOf(reserved.public.players[0]), deliveries);

  // R5 and R6 starts do not collect. R4 harvest consumes stored food, so the
  // exact food baseline is taken at the start of R5 (no harvests in R5-R7).
  view = await stepToRound(api, view, 5);
  assert.equal(view.public.round, 5);
  assert.ok(deliveriesOf(view.public.players[0])["7"], "R5 must not consume the R7 reservation");
  const foodAtR5 = view.public.players[0].supply.food;
  view = await stepToRound(api, view, 6);
  assert.equal(view.public.round, 6);
  assert.equal(view.public.players[0].supply.food, foodAtR5, "R6 start must not collect the reservation");
  assert.ok(deliveriesOf(view.public.players[0])["7"], "R6 must not consume the R7 reservation");
  view = await stepToRound(api, view, 7);
  assert.equal(view.public.round, 7);
  assert.equal(view.public.players[0].supply.food, foodAtR5 + 3,
    "R7 start collects exactly 3 food once");
  assert.ok(!deliveriesOf(view.public.players[0])["7"],
    "the collected delivery must be consumed");

  // Save/restore comparison after collection; no second collection at R8 start.
  const collected = await saveAndReplay(ctx);
  assert.equal(collected.public.players[0].supply.food, foodAtR5 + 3);
  assert.ok(!deliveriesOf(collected.public.players[0])["7"]);
  view = await stepToRound(api, collected, 8);
  // Exactly once: stepping to R8 crosses the R7 harvest, whose feeding
  // consumes 4 stored food in this fixture, so the R8 balance is the
  // post-collection balance minus that feeding — with no second +3.
  assert.equal(view.public.players[0].supply.food, foodAtR5 + 3 - 4,
    "R8 start deducts only the R7 harvest feeding, with no second collection");
  assert.ok(!deliveriesOf(view.public.players[0])["7"],
    "no second E139 delivery is scheduled at R8");
  assert.deepEqual(errors, []);
});

test("E139: round 14 play has no future-round choice and is a no-op", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E139", "E2E_SETUP_E139"],
    definitions: {E2E_SETUP_E139: setupCard()},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_E139");
  view = await driveUntil(api, view,
    v => v.public.round === 14 && v.legal.includes("lessons") &&
      v.public.workers_placed[0] === 0 && v.public.active_player === 0 && !v.decision && !v.harvest,
    safe, 600);
  assert.equal(view.public.round, 14);
  assert.ok(view.hand.includes("E139"));

  await openLessonsAndSelect(ctx, "E139");
  const roundPicker = page.locator("#e139Round");
  const visible = await roundPicker.count() > 0 && await roundPicker.isVisible();
  assert.equal(visible, false, "round 14 must not show a future-round choice");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  view = played.view;
  assert.ok(view.public.players[0].played_cards.includes("E139"));
  assert.deepEqual(deliveriesOf(view.public.players[0]), {},
    "round 14 play must schedule nothing");
  await saveAndReplay(ctx);
  assert.deepEqual(errors, []);
});
