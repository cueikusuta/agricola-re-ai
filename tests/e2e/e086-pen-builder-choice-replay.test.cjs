"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {driveQuiet, openHand, playOccupation, richOccupation, start} =
  require("./support/verify-batch25.cjs");
const {BASE, loadSaveText} = require("./support/verify-batch2.cjs");

const CARD = "E086", SETUP = "E2E_SETUP_E086_TRUE";
const owner = v => v.public.players[0];
const holding = v => owner(v).card_animal_holdings.find(h => h.card_id === CARD);
const deposit = {PlaceWoodOnCard: {card_id: CARD, quantity: 1}};
async function post(ctx, click) {
  const [sent, result] = await Promise.all([
    ctx.page.waitForRequest(r => r.method() === "POST" && new URL(r.url()).pathname === "/api/free"),
    ctx.uiPost("/api/free", click),
  ]);
  assert.equal(result.ok, true, result.text);
  return {view: result.view, payload: sent.postDataJSON()};
}
async function reject(ctx, data) {
  const url = p => new URL(p, BASE).href;
  const state = async () => (await ctx.page.request.get(url("/api/state"))).json();
  const before = await state();
  const response = await ctx.page.request.post(url("/api/free"), {data: {action: data}});
  assert.equal(response.ok(), false);
  assert.deepEqual(await state(), before, "rejected free action is atomic");
}
async function uiDeposit(ctx, v) {
  const p = owner(v), wood = p.supply.wood, stored = holding(v).stored_wood;
  assert.deepEqual(v.free_action_hints.e086_place_wood, deposit);
  await ctx.reload();
  await ctx.page.locator("#free").click();
  await ctx.page.locator("#freeKind").selectOption("e086-place-wood");
  const sent = await post(ctx, () => ctx.page.locator("#confirm").click());
  assert.deepEqual(sent.payload.action, deposit);
  const after = sent.view;
  assert.equal(owner(after).supply.wood, wood - 1);
  assert.equal(holding(after).stored_wood, stored + 1);
  assert.deepEqual(after.public.workers_placed, v.public.workers_placed);
  assert.deepEqual(after.public.work_quota, v.public.work_quota);
  assert.deepEqual(holding(after).animals, holding(v).animals);
  return after;
}
async function takeOne(ctx, v, space, species) {
  v = await driveQuiet(ctx.api, v, x =>
    !x.harvest && !x.decision && x.public.active_player === 0
    && x.public.workers_placed[0] + 1 < x.public.work_quota[0]
    && x.legal.includes(space) && (x.public.animal_accumulations[space] ?? 0) >= 1,
    x => x.legal.includes("meeting_place") ? ["meeting_place", "None"] : undefined);
  assert.equal(owner(v).pet, null);
  const pile = v.public.animal_accumulations[space];
  v = await ctx.api("/api/play", {space, detail: {Animals: {
    animal: species, to_pastures: [], to_stables: [], to_cards: [],
    pet: true, cook: 0, discard: pile - 1,
  }}});
  assert.equal(owner(v).pet, species);
  assert.equal(v.public.active_player, 0);
  assert.equal(v.harvest, null);
  return v;
}
async function uiMovePetToCard(ctx, v) {
  const target = [...holding(v).animals, owner(v).pet];
  await ctx.reload();
  await ctx.page.locator("#free").click();
  await ctx.page.locator("#freeKind").selectOption("RearrangeAnimals");
  await ctx.page.locator("#arrPastures").fill("");
  await ctx.page.locator("#arrStables").fill("");
  await ctx.page.locator("#arrPet").selectOption("none");
  await ctx.page.locator("#arrCard_E086").fill(target.join(","));
  const sent = await post(ctx, () => ctx.page.locator("#confirm").click());
  assert.deepEqual(sent.payload.action.RearrangeAnimals.cards, [{card_id: CARD, animals: target}]);
  assert.equal(owner(sent.view).pet, null);
  assert.deepEqual(holding(sent.view).animals, target);
  assert.equal(holding(sent.view).stored_wood, holding(v).stored_wood);
  return sent.view;
}

test("E086: normal owner deposits one wood, mixed capacity, over-capacity rejection, repeat and replay",
  {timeout: 360000}, async t => {
    const ctx = await start(t, {
      players: 2, cardIds: [CARD, SETUP],
      definitions: {[SETUP]: richOccupation(SETUP, [], {food: 30, wood: 10})},
    });
    let v = await openHand(ctx, SETUP, CARD);
    assert.equal(v.free_action_hints.e086_place_wood, undefined);
    await reject(ctx, deposit);
    v = await playOccupation(ctx, CARD);
    assert.equal(holding(v).stored_wood, 0);
    v = await driveQuiet(ctx.api, v, x => !x.harvest && !x.decision && x.public.active_player === 0);
    await reject(ctx, {PlaceWoodOnCard: {card_id: CARD, quantity: 0}});
    await reject(ctx, {PlaceWoodOnCard: {card_id: CARD, quantity: owner(v).supply.wood + 1}});
    v = await uiDeposit(ctx, v);
    v = await takeOne(ctx, v, "sheep_market", "sheep");
    v = await uiMovePetToCard(ctx, v);
    v = await takeOne(ctx, v, "pig_market", "boar");
    v = await uiMovePetToCard(ctx, v);
    assert.deepEqual(holding(v).animals, ["sheep", "boar"]);
    assert.equal(holding(v).stored_wood, 1);
    v = await takeOne(ctx, v, "sheep_market", "sheep");
    await reject(ctx, {RearrangeAnimals: {
      pasture: [], stables: [], stable_extras: [], pet: null,
      cards: [{card_id: CARD, animals: ["sheep", "boar", "sheep"]}],
    }});
    assert.equal(owner(v).pet, "sheep");
    v = await uiDeposit(ctx, v);
    v = await uiMovePetToCard(ctx, v);
    assert.equal(holding(v).stored_wood, 2);
    assert.deepEqual(holding(v).animals, ["sheep", "boar", "sheep"]);
    const saved = (await ctx.api("/api/save", {})).save_text;
    assert.deepEqual((await loadSaveText(ctx, saved)).public, v.public);
    assert.equal((await ctx.api("/api/save", {})).save_text, saved);
    assert.deepEqual(ctx.errors, []);
  });
