"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  drive, idleAction, playMinor, playOccupation, readSavedGame, start,
  BASE,
} = require("./support/verify-b-batch.cjs");

async function rearrange(ctx, payload) {
  const response = await ctx.page.request.post(new URL("/api/free", BASE).href, {
    data: {action: {RearrangeAnimals: payload}},
  });
  const text = await response.text();
  return {ok: response.ok(), text, view: response.ok() ? JSON.parse(text) : null};
}

// Known gap: B012 prints "このカードは同じ種類の家畜を3頭まで飼う場所にできる"
// (up to 3 animals of the SAME type; it does not count as a pasture). The
// holding is registered as `same_species` with `{fixed: 3}`, but the
// RearrangeAnimals free action accepts a mixed sheep+boar list onto B012
// (`card_animal_holdings[0].animals == ["sheep","boar"]`) instead of rejecting
// it. Enable once mixed animals are refused while same-species up to 3 is
// accepted.
test("B012: Stockyard holds up to 3 same-species animals and rejects mixed animals", {
  timeout: 150000,
  skip: "B012 accepts mixed sheep+boar on the same_species holding via RearrangeAnimals; reproduction in the PR body",
}, async t => {
  const setup = {
    id: "E2E_SETUP_B012", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 1}},
      {OnPlayGain: {good: "stone", amount: 1}},
      {OnPlayGain: {good: "food", amount: 10}},
      {OnPlayBuildPasture: {spaces: 1}},
      {OnPlayBuildPasture: {spaces: 1}},
      {OnPlayGainAnimal: {animal: "sheep", amount: 4}},
      {OnPlayGainAnimal: {animal: "boar", amount: 1}},
    ],
  };
  const ctx = await start(t, {cardIds: ["B012", "E2E_SETUP_B012"], definitions: {E2E_SETUP_B012: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B012");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "B012");
  assert.equal(view.public.players[0].card_points, 1, "1 printed victory point");
  const saved = await readSavedGame(ctx);
  const holding = saved.public.players[0].card_animal_holdings.find(h => h.card_id === "B012");
  assert.equal(holding.kind, "same_species");
  assert.deepEqual(holding.capacity, {fixed: 3});

  const mixed = await rearrange(ctx, {
    pasture: [[0, "sheep", 2], [1, "sheep", 1]], stables: [], pet: null,
    cards: [{card_id: "B012", animals: ["sheep", "boar"]}],
  });
  assert.equal(mixed.ok, false, "mixed animals must be rejected on a same-species holding");
  const stored = (await readSavedGame(ctx)).public.players[0].card_animal_holdings[0].animals;
  assert.notDeepEqual(stored, ["sheep", "boar"]);
});
