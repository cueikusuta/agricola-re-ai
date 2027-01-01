"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");
const {BASE, loadSaveText} = require("./support/verify-batch2.cjs");

const owner = view => view.public.players[0];
const opponent = view => view.public.players[1];
const fieldOf = cell => (cell.tile && typeof cell.tile === "object" ? cell.tile.Field : null);
const planted = p => p.farm
  .map((cell, index) => [index, fieldOf(cell)])
  .filter(([, field]) => field && field.crop && field.remaining > 0);
const sownGrain = p => planted(p).filter(([, field]) => field.crop === "grain").length;

function setupDefinition(id, grainFields) {
  return {
    id, kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "food", amount: 30}},
      {OnPlayGain: {good: "grain", amount: 3}},
      {OnPlayGain: {good: "vegetable", amount: 2}},
      {OnPlayPlowField: {fields: 3, adjacent: false, vegetable_only: false}},
      {OnPlaySowCrop: {crop: "grain", max_fields: grainFields}},
      {OnPlaySowCrop: {crop: "vegetable", max_fields: 1}},
    ],
  };
}

async function playSetup(ctx, api, view, id) {
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest && v.hand.includes(id),
    idle, 400);
  return playOccupation(ctx, id);
}

async function rejectPlay(ctx, payload) {
  const read = async () => (await ctx.page.request.get(new URL("/api/state", BASE).href)).json();
  const before = await read();
  const response = await ctx.page.request.post(new URL("/api/play", BASE).href, {data: payload});
  assert.equal(response.ok(), false, "prerequisite failure must reject the play");
  const after = await read();
  assert.equal(after.public.players[0].supply.grain, before.public.players[0].supply.grain,
    "rejected play yields no grain");
  assert.equal(after.public.players[0].supply.vegetable, before.public.players[0].supply.vegetable,
    "rejected play yields no vegetable");
  assert.equal(after.public.players[0].played_cards.includes("E025"), false,
    "rejected play does not enter the played area");
}

// E025 豊作 (Bumper Crop): minor improvement, no cost, prerequisite 2 sown
// grain fields, 1 printed point. On play, immediately run the field phase
// for the owner's farm only (no feeding/breeding, no granted action).
test("E025: Web MeetingPlace play harvests only the owner field phase", {
  timeout: 360000,
}, async t => {
  const SETUP = "E2E_SETUP_E025";
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E025", SETUP],
    definitions: {[SETUP]: setupDefinition(SETUP, 2)},
  });
  const {api, errors} = ctx;
  let view = await playSetup(ctx, api, ctx.view, SETUP);
  assert.equal(sownGrain(owner(view)), 2, "setup sows two grain fields");
  assert.equal(planted(owner(view)).filter(([, field]) => field.crop === "vegetable").length, 1,
    "setup sows one vegetable field");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E025"),
    idle, 700);
  const before = owner(view);
  const beforeOpponent = opponent(view);
  const beforeTiles = new Map(planted(before).map(([index, field]) => [index, {...field}]));
  assert.ok(beforeTiles.size >= 3, "two grain and one vegetable fields stand");
  assert.equal([...beforeTiles.values()].filter(field => field.crop === "grain").length, 2,
    "two grain fields stand");
  assert.equal([...beforeTiles.values()].filter(field => field.crop === "vegetable").length, 1,
    "one vegetable field stands");
  const beforeOpponentFarm = JSON.parse(JSON.stringify(beforeOpponent.farm));
  const beforeOpponentSupply = {...beforeOpponent.supply};
  const beforeOpponentFamily = beforeOpponent.family;
  const beforeRound = view.public.round;
  const beforeCards = view.standings.scores[0].categories.cards;

  view = await playMinor(ctx, "E025");
  const after = owner(view);
  const afterOpponent = opponent(view);
  assert.ok(after.played_cards.includes("E025"), "the card stays in the played area");
  assert.equal(after.supply.grain, before.supply.grain + 2, "two grain are harvested immediately");
  assert.equal(after.supply.vegetable, before.supply.vegetable + 1, "one vegetable is harvested immediately");
  for (const [index, field] of beforeTiles) {
    assert.equal(fieldOf(after.farm[index]).remaining, field.remaining - 1,
      `field ${index} loses exactly one crop`);
    assert.equal(fieldOf(after.farm[index]).crop, field.crop, `field ${index} keeps its crop`);
  }
  assert.deepEqual(afterOpponent.farm, beforeOpponentFarm, "opponent farm is unchanged");
  assert.deepEqual(afterOpponent.supply, beforeOpponentSupply, "opponent supply is unchanged");
  assert.equal(afterOpponent.family, beforeOpponentFamily, "opponent family is unchanged");
  assert.equal(after.supply.food, before.supply.food, "no feeding consumes food");
  assert.equal(after.family, before.family, "no breeding grows the family");
  assert.equal(view.public.round, beforeRound, "no round advance occurs");
  assert.equal(view.standings.scores[0].categories.cards, beforeCards + 1, "printed 1 point is scored");
  assert.equal(view.decision, null, "no granted improvement action pauses");
  assert.equal(view.harvest, null, "no harvest starts");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E025"));
    assert.equal(loaded.public.players[0].supply.grain, after.supply.grain);
    assert.equal(loaded.public.players[0].supply.vegetable, after.supply.vegetable);
  });
  const saved = (await ctx.api("/api/save", {})).save_text;
  assert.deepEqual((await loadSaveText(ctx, saved)).public, view.public, "save reload replays to the same public state");
  assert.equal((await ctx.api("/api/save", {})).save_text, saved, "save text is stable after reload");
  assert.deepEqual(errors, []);
});

test("E025: one sown grain field rejects the Web play atomically", {
  timeout: 360000,
}, async t => {
  const SETUP = "E2E_SETUP_E025_ONE";
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E025", SETUP],
    definitions: {[SETUP]: setupDefinition(SETUP, 1)},
  });
  const {api, errors} = ctx;
  let view = await playSetup(ctx, api, ctx.view, SETUP);
  assert.equal(sownGrain(owner(view)), 1, "setup sows only one grain field");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E025"),
    idle, 700);
  await rejectPlay(ctx, {space: "meeting_place", detail: {PlayMinor: {card_id: "E025"}}});
  assert.deepEqual(errors, []);
});
