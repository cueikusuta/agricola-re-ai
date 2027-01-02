// batch23 before measurement
"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {BASE, animalCount, driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start} =
  require("./support/verify-batch7.cjs");

// Real registry D044/D045, normally dealt in deterministic isolated hands.
// Setup occupations supply only affordable initial materials/food; all
// fencing, animal purchases, card plays, deliveries and feeding are engine actions.
const owner = v => v.public.players[0];
const quietSpaces = ["reed_bank", "clay_pit", "hollow", "grain_seeds", "western_quarry", "eastern_quarry",
  "copse", "grove", "forest"];
const quiet = v => {
  const id = quietSpaces.find(s => v.legal.includes(s));
  return id ? [id, "None"] : null;
};
const ready = (v, space) => v.legal.includes(space) && v.public.workers_placed[0] === 0 &&
  v.public.active_player === 0 && !v.harvest && !v.decision;
const sheep = v => animalCount(owner(v), "sheep");
let uiMs = 0;
const timed = async fn => { const t0 = Date.now(); try { return await fn(); } finally { uiMs += Date.now() - t0; } };

function markers(v, card, rounds) {
  const records = Object.entries(owner(v).round_space_deliveries ?? {})
    .flatMap(([round, entries]) => entries.filter(x => x.card_id === card)
      .map(x => ({round: Number(round), payload: x.payload})))
    .sort((a, b) => a.round - b.round);
  assert.deepEqual(records, rounds.map(round => ({round, payload: {good: {good: "food", amount: 1}}})));
  assert.equal(v.public.players.slice(1).some(p => Object.values(p.round_space_deliveries ?? {})
    .flat().some(x => x.card_id === card)), false, "only the owner has this card's markers");
}

async function replay(ctx, view, card, expected) {
  const raw = (await ctx.api("/api/save", {})).save_text;
  const before = JSON.parse(raw);
  assert.ok(before.game.log.integrity_hash);
  const restored = await timed(() => saveReload(ctx, loaded => {
    assert.deepEqual(loaded.public, view.public);
    markers(loaded, card, expected);
  }));
  const after = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.equal(after.game.log.integrity_hash, before.game.log.integrity_hash);
  return restored;
}

async function collectRound(ctx, view, round, due) {
  const beforeFood = owner(view).supply.food;
  let feeding = 0;
  const startRound = view.public.round;
  assert.equal(round, startRound + 1);
  for (let i = 0; i < 30 && view.public.round === startRound; i++) {
    assert.equal(view.decision, null);
    if (view.harvest) {
      const preview = view.harvest.preview.players[0];
      assert.equal(preview.supply.food, beforeFood, "no other food operation during round");
      feeding = preview.family * 2;
      assert.ok(beforeFood >= feeding, "food covers ordinary feeding without consuming sheep");
      view = await finishHarvest(ctx.api, view);
    } else {
      const action = quiet(view);
      assert.ok(action, "non-food legal action");
      view = await ctx.api("/api/play", {space: action[0], detail: action[1]});
    }
  }
  assert.equal(view.public.round, round);
  assert.equal(owner(view).supply.food, beforeFood - feeding + (due ? 1 : 0),
    "only due food is granted at start, net ordinary feeding");
  return view;
}

async function prepare(t, card, late) {
  const setup = "E2E_SETUP_" + card;
  const second = "E2E_SECOND_" + card;
  const definitions = {[setup]: setupOccupation(setup, {food: 30, stone: 3, wood: card === "D044" ? 3 : 12})};
  const cardIds = [card, setup];
  if (card === "D044") {
    definitions[second] = setupOccupation(second, {food: 10});
    cardIds.push(second);
  }
  const ctx = await start(t, {players: 2, cardIds, definitions});
  let view = await driveUntil(ctx.api, ctx.view, v => ready(v, "lessons"), quiet);
  view = await timed(() => playOccupation(ctx, setup));
  if (card === "D044") {
    view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place"), quiet);
    const snapshot = view.public;
    const rejected = await ctx.page.request.post(new URL("/api/play", BASE).href, {
      data: {space: "meeting_place", detail: {PlayMinor: {card_id: card}}},
    });
    assert.equal(rejected.ok(), false, "one occupation is insufficient");
    await ctx.reload();
    view = await ctx.page.evaluate(() => state);
    assert.deepEqual(view.public, snapshot, "rejection is atomic");
    view = await driveUntil(ctx.api, view, v => ready(v, "lessons"), quiet);
    view = await timed(() => playOccupation(ctx, second));
  } else {
    view = await driveUntil(ctx.api, view, v => ready(v, "fencing"), quiet);
    const fenced = await timed(async () => {
    await ctx.reload();
    await ctx.openSpace("fencing");
    await ctx.page.locator("#pastures").fill("1,2,6,7");
    return ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
    });
    assert.equal(fenced.ok, true, fenced.text);
    view = fenced.view;
    assert.equal(owner(view).pastures[0].cells.length, 4);
    view = await driveUntil(ctx.api, view, v => ready(v, "sheep_market") &&
      v.public.animal_accumulations.sheep_market >= 2, quiet);
    const pile = view.public.animal_accumulations.sheep_market;
    const kept = Math.min(3, pile);
    const taken = await timed(async () => {
    await ctx.reload();
    await ctx.openSpace("sheep_market");
    await ctx.page.locator("#animalPastures").fill(owner(view).pastures[0].id + ":" + kept);
    await ctx.page.locator("#discard").fill(String(pile - kept));
    return ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
    });
    assert.equal(taken.ok, true, taken.text);
    view = taken.view;
    assert.equal(sheep(view), kept, "real market sheep placed in legal pasture");
  }

  view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place") &&
    (late ? v.public.round >= 13 : true), quiet);
  const round = view.public.round;
  const count = card === "D044" ? owner(view).supply.wood : sheep(view);
  assert.ok(count >= 2, "a multi-round real count is required");
  if (late) assert.ok(round >= 13 && round <= 14);
  else assert.ok(round <= 11, "early case leaves at least three rounds");
  const food = owner(view).supply.food;
  const stone = owner(view).supply.stone;
  const wood = owner(view).supply.wood;
  const animals = sheep(view);
  assert.ok(view.hand.includes(card));
  const meetingFood = view.public.accumulations.meeting_place ?? 0;
  view = await timed(() => playMinor(ctx, card));
  assert.equal(view.public.round, round);
  assert.ok(owner(view).played_cards.includes(card));
  assert.equal(view.hand.includes(card), false);
  assert.equal(owner(view).supply.stone, stone - (card === "D044" ? 1 : 2));
  assert.equal(owner(view).supply.food, food + meetingFood - (card === "D044" ? 1 : 0));
  assert.equal(owner(view).supply.wood, wood, "wood is counted, never paid");
  assert.equal(sheep(view), animals, "sheep are counted, never paid");
  const expected = Array.from({length: Math.min(count, 14 - round)}, (_, i) => round + i + 1);
  if (late) assert.ok(expected.length < count, "late count exceeds remaining round spaces");
  markers(view, card, expected);
  view = await replay(ctx, view, card, expected);
  for (let i = 0; i < expected.length; i++) {
    view = await collectRound(ctx, view, expected[i], true);
    markers(view, card, expected.slice(i + 1));
    if (i === 0) view = await replay(ctx, view, card, expected.slice(i + 1));
  }
  if (view.public.round < 14) {
    view = await collectRound(ctx, view, view.public.round + 1, false);
    markers(view, card, []);
  }
  await replay(ctx, view, card, []);
  console.log("BATCH23_UI_MS_BEFORE d044 " + uiMs);
  assert.deepEqual(ctx.errors, []);
}

for (const card of ["D044", "D045"]) {
  for (const late of [false, true]) {
    test(card + ": real browser play, fixed food markers, " + (late ? "R14 cap" : "early receipt") + " and canonical replay",
      {timeout: 300000}, t => prepare(t, card, late));
  }
}
// batch23 before remeasure
