"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {BASE, driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start} =
  require("./support/verify-batch7.cjs");

// Real registry E044 飼料ビート (Fodder Beets), normally dealt in an isolated hand.
// The setup occupation supplies only food for ordinary harvest feeding; all
// plowing, prerequisite rejection, card play, delivery receipts, and replay go
// through the live engine and browser UI.
const CARD = "E044";
const owner = v => v.public.players[0];
const quietSpaces = [
  "reed_bank", "clay_pit", "hollow", "grain_seeds", "western_quarry",
  "eastern_quarry", "copse", "grove", "forest",
];
const quiet = v => {
  const id = quietSpaces.find(s => v.legal.includes(s));
  return id ? [id, "None"] : null;
};
const ready = (v, space) => v.legal.includes(space) && v.public.workers_placed[0] === 0 &&
  v.public.active_player === 0 && !v.harvest && !v.decision;

function markers(v, rounds) {
  const records = Object.entries(owner(v).round_space_deliveries ?? {})
    .flatMap(([round, entries]) => entries.filter(x => x.card_id === CARD)
      .map(x => ({round: Number(round), payload: x.payload})))
    .sort((a, b) => a.round - b.round);
  assert.deepEqual(records, rounds.map(round => ({round, payload: {good: {good: "food", amount: 1}}})));
  assert.equal(v.public.players.slice(1).some(p => Object.values(p.round_space_deliveries ?? {})
    .flat().some(x => x.card_id === CARD)), false, "only the owner holds E044 markers");
}

async function replay(ctx, view, expected) {
  const raw = (await ctx.api("/api/save", {})).save_text;
  const before = JSON.parse(raw);
  assert.ok(before.game.log.integrity_hash);
  const restored = await saveReload(ctx, loaded => {
    assert.deepEqual(loaded.public, view.public);
    markers(loaded, expected);
  });
  const after = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.equal(after.game.log.integrity_hash, before.game.log.integrity_hash);
  return restored;
}

async function plowOneField(ctx, view) {
  view = await driveUntil(ctx.api, view, v =>
    ready(v, "farmland") && (v.detail_hints?.farmland?.plow_cells ?? []).length > 0, quiet);
  const cell = vCell(view);
  await ctx.reload();
  await ctx.openSpace("farmland");
  await ctx.page.locator("#cell").fill(String(cell));
  const plowed = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(plowed.ok, true, plowed.text);
  return plowed.view;
}

function vCell(view) {
  return view.detail_hints.farmland.plow_cells[0];
}

function countFields(view) {
  return owner(view).farm.filter(cell => cell.tile && typeof cell.tile === "object" && cell.tile.Field).length;
}

async function collectRound(ctx, view, round, due) {
  const beforeFood = owner(view).supply.food;
  const startRound = view.public.round;
  let feeding = 0;
  assert.equal(round, startRound + 1);
  for (let i = 0; i < 30 && view.public.round === startRound; i++) {
    assert.equal(view.decision, null);
    if (view.harvest) {
      const preview = view.harvest.preview.players[0];
      assert.equal(preview.supply.food, beforeFood, "no unrelated food effect before harvest");
      feeding = preview.family * 2;
      assert.ok(beforeFood >= feeding, "stored food covers ordinary feeding");
      view = await finishHarvest(ctx.api, view);
    } else {
      const action = quiet(view);
      assert.ok(action, "non-food legal action");
      view = await ctx.api("/api/play", {space: action[0], detail: action[1]});
    }
  }
  assert.equal(view.public.round, round);
  assert.equal(owner(view).supply.food, beforeFood - feeding + (due ? 1 : 0),
    `round ${round} food delta net ordinary feeding`);
  return view;
}

test("E044: 2-field rejection, round 6 marks strictly unplayed odd rounds [7,9,11,13], receipt & replay", {
  timeout: 300000,
}, async t => {
  const setup = "E2E_SETUP_E044_R6";
  const definitions = {[setup]: setupOccupation(setup, {food: 40})};
  const ctx = await start(t, {players: 2, cardIds: [CARD, setup], definitions});
  let view = await driveUntil(ctx.api, ctx.view, v => ready(v, "lessons"), quiet);
  view = await playOccupation(ctx, setup);

  view = await plowOneField(ctx, view);
  view = await plowOneField(ctx, view);
  assert.equal(countFields(view), 2);

  view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place"), quiet);
  const snapshot = view.public;
  const denied = await ctx.page.request.post(new URL("/api/play", BASE).href, {
    data: {space: "meeting_place", detail: {PlayMinor: {card_id: CARD}}},
  });
  assert.equal(denied.ok(), false, "2 fields cannot satisfy E044 prerequisite");
  await ctx.reload();
  view = await ctx.page.evaluate(() => state);
  assert.deepEqual(view.public, snapshot, "prerequisite rejection is atomic");

  view = await plowOneField(ctx, view);
  assert.equal(countFields(view), 3);

  view = await driveUntil(ctx.api, view, v =>
    ready(v, "meeting_place") && v.public.round >= 6 && v.public.round % 2 === 0 && v.public.round <= 10,
  v => (v.public.round === 4 || v.public.round === 5) && v.legal.includes("meeting_place")
    ? ["meeting_place", "None"]
    : quiet(v));
  const playRound = view.public.round;
  const foodBefore = owner(view).supply.food;
  const meetingFood = view.public.accumulations.meeting_place ?? 0;
  view = await playMinor(ctx, CARD);
  assert.equal(view.public.round, playRound);
  assert.ok(owner(view).played_cards.includes(CARD));
  assert.equal(owner(view).supply.food, foodBefore + meetingFood, "no immediate E044 food");

  // Unplayed odd rounds strictly after `playRound` (e.g. R6 -> [7, 9, 11, 13] = 4 markers).
  let expected = [];
  for (let r = playRound + 1; r <= 14; r++) {
    if (r % 2 === 1) expected.push(r);
  }
  assert.ok(expected.length >= 2, `expected multiple unplayed odd rounds after R${playRound}`);
  markers(view, expected);
  view = await replay(ctx, view, expected);

  for (let round = playRound + 1; round <= 14; round++) {
    const due = expected.includes(round);
    view = await collectRound(ctx, view, round, due);
    expected = expected.filter(r => r > round);
    markers(view, expected);
    if (round === playRound + 1 || round === playRound + 2) view = await replay(ctx, view, expected);
  }
  await replay(ctx, view, []);
  assert.deepEqual(ctx.errors, []);
});

test("E044: played in odd round 13 marks zero unplayed odd rounds, canonical replay", {
  timeout: 300000,
}, async t => {
  const setup = "E2E_SETUP_E044_R13";
  const definitions = {[setup]: setupOccupation(setup, {food: 40})};
  const ctx = await start(t, {players: 2, cardIds: [CARD, setup], definitions});
  let view = await driveUntil(ctx.api, ctx.view, v => ready(v, "lessons"), quiet);
  view = await playOccupation(ctx, setup);

  for (let i = 0; i < 3; i++) {
    view = await plowOneField(ctx, view);
  }
  assert.equal(countFields(view), 3);

  view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place") && v.public.round === 13,
    v => (v.public.round === 11 || v.public.round === 12) && v.legal.includes("meeting_place")
      ? ["meeting_place", "None"]
      : quiet(v));
  const foodBefore = owner(view).supply.food;
  const meetingFood = view.public.accumulations.meeting_place ?? 0;
  view = await playMinor(ctx, CARD);
  assert.equal(view.public.round, 13);
  assert.ok(owner(view).played_cards.includes(CARD));
  assert.equal(owner(view).supply.food, foodBefore + meetingFood, "no immediate E044 food");

  // Round 13 is already in progress, so no unplayed odd round remains.
  markers(view, []);
  view = await replay(ctx, view, []);
  view = await collectRound(ctx, view, 14, false);
  markers(view, []);
  await replay(ctx, view, []);
  assert.deepEqual(ctx.errors, []);
});
