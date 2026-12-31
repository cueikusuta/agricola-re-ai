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

// ---------------------------------------------------------------------------
// Independent re-verification (2026-12-31): the *minimum* legal future round
// (`current_round + 1`) chosen through the normal browser UI, with the food
// balance read from the real save state so that the reservation is provably
// owner-only and collected exactly once. This case deliberately uses no
// helper card, no injected supplies and no direct state injection: E139 comes
// from the production "implemented" registry, is dealt through `/api/new`, and
// the placeholder fixture cards carry only an unplayable round-14 prerequisite.

const NON_FOOD_SPACES = [
  "grain_seeds", "forest", "clay_pit", "reed_bank", "copse", "grove", "hollow",
];

const nonFoodAction = view => {
  const space = NON_FOOD_SPACES.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
};

async function readSaveGame(ctx) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  return JSON.parse(saved.save_text).game;
}

// Advance by ordinary placements that cannot change the human's food, and
// assert the balance on every intermediate view. `expectedFood` encodes the
// only collection this card may perform, so a second (or missing) delivery is
// reported against the exact round where it went wrong.
async function advanceCheckingFood(api, view, target, expectedFood) {
  let current = view;
  for (let step = 0; step < 400; step++) {
    if (current.harvest) {
      current = await finishHarvest(api, current);
      continue;
    }
    assert.ok(!current.decision,
      `unexpected decision ${current.decision?.type} at round ${current.public.round}`);
    assert.equal(current.public.finished, false, "game finished before the checked rounds");
    assert.equal(current.public.players[0].supply.food, expectedFood(current.public.round),
      `unexpected food balance at round ${current.public.round}`);
    if (current.public.round >= target) return current;
    const action = nonFoodAction(current);
    assert.ok(action, `no non-food setup action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1]});
  }
  throw new Error(`did not reach round ${target}`);
}

test("E139: the next round can be chosen in the normal UI and pays 1 food once, to the owner only", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {players: 2, cardIds: ["E139"]});
  const {api, errors, page} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.public.round === 1 && v.legal.includes("lessons") &&
      v.public.workers_placed[0] === 0 && v.public.active_player === 0 && !v.decision && !v.harvest,
    safe, 60);
  assert.equal(view.public.round, 1);
  assert.ok(view.hand.includes("E139"), "E139 must be dealt into the human hand");
  // E139 is the first occupation, so the Lessons fee is 0 food and the
  // play-time balance is the reference for the single later collection.
  const baseFood = view.public.players[0].supply.food;

  await openLessonsAndSelect(ctx, "E139");
  const picker = page.locator("#e139Round");
  assert.equal(await picker.isVisible(), true,
    "the Web UI must offer E139's future-round choice from round 1");
  const offered = await picker.locator("option").evaluateAll(options =>
    options.map(option => ({value: Number(option.value), label: option.textContent})));
  assert.deepEqual(offered.map(option => option.value),
    [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14],
    "every future round through 14 must be offered, and nothing else");
  assert.deepEqual(offered.map(option => option.label),
    [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14].map(round => `ラウンド${round}（食料${round - 1}）`),
    "the previewed amount must be the chosen round minus the current round");

  await picker.selectOption("2");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  view = played.view;
  assert.ok(view.public.players[0].played_cards.includes("E139"),
    "E139 must stay in the played area");
  assert.equal(view.public.players[0].supply.food, baseFood,
    "the first occupation at Lessons is free and the reservation gains nothing at play time");
  const expectedDelivery = [{card_id: "E139", payload: {good: {good: "food", amount: 1}}}];
  assert.deepEqual(Object.keys(deliveriesOf(view.public.players[0])), ["2"],
    "only the chosen round may carry a reservation");
  assert.deepEqual(deliveriesOf(view.public.players[0])["2"], expectedDelivery);
  assert.deepEqual(deliveriesOf(view.public.players[1]), {},
    "the other player must not receive E139's reservation");

  // Full save state, not the human-filtered view: the opponent owns nothing.
  let save = await readSaveGame(ctx);
  assert.deepEqual((save.public.players[0].round_space_deliveries ?? {})["2"], expectedDelivery);
  assert.deepEqual(save.public.players[1].round_space_deliveries ?? {}, {},
    "the opponent must never own an E139 reservation");

  // Save/restore + replay while the reservation is pending.
  const reserved = await saveAndReplay(ctx);
  assert.deepEqual(deliveriesOf(reserved.public.players[0])["2"], expectedDelivery);

  // Round 2 starts: exactly 1 food, no earlier or later round.
  const expectedFood = round => (round <= 1 ? baseFood : baseFood + 1);
  let current = await advanceCheckingFood(api, reserved, 2, expectedFood);
  assert.equal(current.public.round, 2);
  assert.equal(current.public.players[0].supply.food, baseFood + 1,
    "the round-2 start collects exactly 1 food");
  assert.ok(!deliveriesOf(current.public.players[0])["2"],
    "the collected reservation must be consumed");

  // Save/restore + replay after the collection.
  const collected = await saveAndReplay(ctx);
  save = await readSaveGame(ctx);
  assert.equal(save.public.players[0].supply.food, baseFood + 1);
  assert.deepEqual(save.public.players[0].round_space_deliveries ?? {}, {},
    "the collected reservation must be gone from the save state");
  assert.deepEqual(save.public.players[1].round_space_deliveries ?? {}, {});

  // No second collection at the next round start.
  current = await advanceCheckingFood(api, collected, 3, expectedFood);
  assert.equal(current.public.round, 3);
  assert.equal(current.public.players[0].supply.food, baseFood + 1,
    "the round-3 start must not collect again");
  assert.deepEqual(deliveriesOf(current.public.players[0]), {});
  save = await readSaveGame(ctx);
  assert.deepEqual(save.public.players[1].round_space_deliveries ?? {}, {},
    "the opponent must never own an E139 reservation");
  await saveAndReplay(ctx);
  assert.deepEqual(errors, []);
});
