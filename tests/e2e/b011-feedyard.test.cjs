"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  advanceUntil, drive, idleAction, playMinor, playOccupation, readSavedGame, safeIdle, saveReload, start,
  BASE,
} = require("./support/verify-b-batch.cjs");

const FEED = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
  extra_crafting: [],
};

async function rearrange(ctx, payload) {
  const response = await ctx.page.request.post(new URL("/api/free", BASE).href, {
    data: {action: {RearrangeAnimals: payload}},
  });
  const text = await response.text();
  return {ok: response.ok(), text, view: response.ok() ? JSON.parse(text) : null};
}

test("B011: Feedyard holds mixed animals up to the pasture count and pays unused-capacity food after breeding", {
  timeout: 180000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_B011", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "clay", amount: 1}},
      {OnPlayGain: {good: "grain", amount: 1}},
      {OnPlayGain: {good: "food", amount: 10}},
      {OnPlayBuildPasture: {spaces: 1}},
      {OnPlayBuildPasture: {spaces: 1}},
      {OnPlayGainAnimal: {animal: "sheep", amount: 2}},
      {OnPlayGainAnimal: {animal: "boar", amount: 1}},
    ],
  };
  const ctx = await start(t, {cardIds: ["B011", "E2E_SETUP_B011"], definitions: {E2E_SETUP_B011: setup}});
  const {errors, api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B011");
  assert.equal(view.public.players[0].pastures.length, 2, "two one-cell pastures hold the setup animals");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  const before = view.public.players[0];
  view = await playMinor(ctx, "B011");
  const after = view.public.players[0];
  assert.equal(after.supply.clay, before.supply.clay - 1, "1 clay cost");
  assert.equal(after.supply.grain, before.supply.grain - 1, "1 grain cost");
  assert.ok(after.played_cards.includes("B011"));
  assert.equal(after.card_points, 1, "1 printed victory point");

  const savedPlay = await readSavedGame(ctx);
  const holdingPlay = savedPlay.public.players[0].card_animal_holdings.find(h => h.card_id === "B011");
  assert.ok(holdingPlay, "B011 registers an animal holding");
  assert.equal(holdingPlay.kind, "mixed");
  assert.equal(holdingPlay.capacity, "per_pasture");
  assert.equal(holdingPlay.unused_food_yield, true);

  const mixed = await rearrange(ctx, {
    pasture: [[0, "sheep", 1], [1, null, 0]], stables: [], pet: null,
    cards: [{card_id: "B011", animals: ["sheep", "boar"]}],
  });
  assert.equal(mixed.ok, true, mixed.text);
  let holdings = (await readSavedGame(ctx)).public.players[0].card_animal_holdings;
  assert.deepEqual(holdings[0].animals, ["sheep", "boar"], "sheep and boar share the card");

  const overflow = await rearrange(ctx, {
    pasture: [[0, null, 0], [1, null, 0]], stables: [], pet: null,
    cards: [{card_id: "B011", animals: ["sheep", "sheep", "boar"]}],
  });
  assert.equal(overflow.ok, false, "3 animals exceed the 2-pasture capacity");
  assert.match(overflow.text, /card holding capacity exceeded/);

  const oneOnCard = await rearrange(ctx, {
    pasture: [[0, "sheep", 1], [1, "boar", 1]], stables: [], pet: null,
    cards: [{card_id: "B011", animals: ["sheep"]}],
  });
  assert.equal(oneOnCard.ok, true, oneOnCard.text);
  holdings = (await readSavedGame(ctx)).public.players[0].card_animal_holdings;
  assert.deepEqual(holdings[0].animals, ["sheep"], "one animal leaves one unused slot for the breeding yield");

  view = await advanceUntil(ctx, view, v => !!v.harvest, safeIdle, 240);
  assert.equal(view.harvest?.phase, "feeding", "the round 4 harvest starts with feeding");
  let current = await api("/api/harvest", {feeding: FEED});
  assert.equal(current.harvest?.phase, "breeding");
  const foodAfterFeeding = current.harvest.preview.players[0].supply.food;
  current = await api("/api/harvest", {breeding: {births: [{species: "sheep", destination: "Discard"}]}});
  assert.equal(current.harvest ?? null, null, "the harvest completes");
  assert.equal(current.public.players[0].supply.food, foodAfterFeeding + 1,
    "the unused B011 slot yields 1 food after the breeding phase");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B011"));
  });
  const reloaded = await readSavedGame(ctx);
  const stored = reloaded.public.players[0].card_animal_holdings.find(h => h.card_id === "B011");
  assert.deepEqual(stored.animals, ["sheep"]);
  assert.deepEqual(errors, []);
});
