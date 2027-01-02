"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  advanceUntil, drive, idleAction, playMinor, playOccupation, readSavedGame, safeIdle, start,
  BASE,
} = require("./support/verify-b-batch.cjs");

const FEED_SHEEP_FIRST = {
  priorities: ["sheep", "boar", "cattle", "stored_food", "joinery", "pottery", "basketry", "vegetables", "grain"],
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

async function uiRearrange(ctx, {pastures, stables = "", pet = "none", cards = {}}, expectOk = true) {
  await ctx.reload();
  const {page} = ctx;
  await page.locator("#free").click();
  await page.locator("#freeKind").selectOption("RearrangeAnimals");
  await page.locator("#arrPastures").fill(pastures);
  await page.locator("#arrStables").fill(stables);
  await page.locator("#arrPet").selectOption(pet);
  for (const [id, animals] of Object.entries(cards)) {
    await page.locator("#arrCard_" + id).fill(animals);
  }
  const [request, response] = await Promise.all([
    page.waitForRequest(r => new URL(r.url()).pathname === "/api/free" && r.method() === "POST"),
    page.waitForResponse(r => new URL(r.url()).pathname === "/api/free" && r.request().method() === "POST"),
    page.locator("#confirm").click(),
  ]);
  const text = await response.text();
  const view = response.ok() ? JSON.parse(text) : null;
  if (expectOk) {
    assert.equal(response.ok(), true, text);
    await page.waitForFunction(() => !busy);
  }
  return {request: request.postDataJSON(), ok: response.ok(), text, view};
}

// B012 prints "このカードは同じ種類の家畜を3頭まで飼う場所にできる" (up to 3
// animals of the SAME type; it does not count as a pasture). The holding is
// registered as `same_species` with `{fixed: 3}`; RearrangeAnimals must accept
// same-species animals up to 3 and reject a mixed sheep+boar list.
test("B012: Stockyard holds up to 3 same-species animals and rejects mixed animals", {
  timeout: 150000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_B012", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 1}},
      {OnPlayGain: {good: "stone", amount: 1}},
      {OnPlayGain: {good: "clay", amount: 3}},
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

  const accepted = await uiRearrange(ctx, {
    pastures: "0:sheep:1;1:boar:1", cards: {B012: "sheep,sheep,sheep"},
  });
  assert.deepEqual(
    accepted.request.action.RearrangeAnimals.cards,
    [{card_id: "B012", animals: ["sheep", "sheep", "sheep"]}],
    "the Web editor must submit the full same-species replacement",
  );
  const stored = (await readSavedGame(ctx)).public.players[0].card_animal_holdings
    .find(h => h.card_id === "B012").animals;
  assert.deepEqual(stored, ["sheep", "sheep", "sheep"]);
  view = accepted.view;

  const mixed = await uiRearrange(ctx, {
    pastures: "0:sheep:2;1:sheep:1", cards: {B012: "sheep,boar"},
  }, false);
  assert.equal(mixed.ok, false, "mixed animals must be rejected on a same-species holding");
  const afterMixed = (await readSavedGame(ctx)).public.players[0].card_animal_holdings
    .find(h => h.card_id === "B012").animals;
  assert.deepEqual(afterMixed, ["sheep", "sheep", "sheep"],
    "the rejected Web replacement must keep the saved same-species holding");

  // Give the owner a cooking hearth so feeding can consume a card-held sheep.
  view = await drive(ctx.api, view,
    v => v.legal.includes("major_improvement") && !v.decision && v.public.active_player === 0,
    v => idleAction(v));
  view = await ctx.api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: "fireplace2", instant_bake: 0}},
  });
  view = await advanceUntil(ctx, view, v => !!v.harvest, safeIdle, 240);
  assert.equal(view.harvest?.phase, "feeding", "round 4 reaches the feeding phase");
  view = await ctx.api("/api/harvest", {feeding: FEED_SHEEP_FIRST});
  assert.equal(view.harvest?.phase, "breeding");
  const fedHolding = view.harvest.preview.players[0].card_animal_holdings
    .find(h => h.card_id === "B012");
  assert.ok(fedHolding.animals.length < 3,
    "feeding with sheep first must consume sheep held on B012");
  const fedAnimals = fedHolding.animals.join(",");

  // The breeding arrangement editor must initialize from the post-feeding
  // preview and accept a before-birth replacement that saves.
  await ctx.reload();
  await ctx.page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  assert.equal(await ctx.page.locator("#arrCard_B012").inputValue(), fedAnimals,
    "breeding arrangement must start from the preview after feeding");
  await ctx.page.locator("#arrange").check();
  await ctx.page.locator("#arrPastures").fill("0:sheep:1;1:boar:1");
  await ctx.page.locator("#arrStables").fill("");
  await ctx.page.locator("#arrPet").selectOption("none");
  await ctx.page.locator("#arrCard_B012").fill("sheep");
  const [breedRequest, breedResponse] = await Promise.all([
    ctx.page.waitForRequest(r => new URL(r.url()).pathname === "/api/harvest" && r.method() === "POST"),
    ctx.page.waitForResponse(r => new URL(r.url()).pathname === "/api/harvest" && r.request().method() === "POST"),
    ctx.page.locator("#confirm").click(),
  ]);
  const breedText = await breedResponse.text();
  assert.equal(breedResponse.ok(), true, breedText);
  const breedingPayload = breedRequest.postDataJSON().breeding;
  assert.deepEqual(breedingPayload.before_birth.cards,
    [{card_id: "B012", animals: ["sheep"]}],
    "the breeding editor must submit the replacement card holding");
  const complete = JSON.parse(breedText);
  assert.equal(complete.harvest ?? null, null, "the harvest completes");
  const savedAfterBreeding = (await readSavedGame(ctx)).public.players[0].card_animal_holdings
    .find(h => h.card_id === "B012").animals;
  assert.deepEqual(savedAfterBreeding, ["sheep"]);
});
