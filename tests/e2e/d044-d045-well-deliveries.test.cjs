"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {BASE, animalCount, driveUntil, finishHarvest, setupOccupation, start} =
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

function markers(v, card, rounds) {
  const records = Object.entries(owner(v).round_space_deliveries ?? {})
    .flatMap(([round, entries]) => entries.filter(x => x.card_id === card)
      .map(x => ({round: Number(round), payload: x.payload})))
    .sort((a, b) => a.round - b.round);
  assert.deepEqual(records, rounds.map(round => ({round, payload: {good: {good: "food", amount: 1}}})));
  assert.equal(v.public.players.slice(1).some(p => Object.values(p.round_space_deliveries ?? {})
    .flat().some(x => x.card_id === card)), false, "only the owner has this card's markers");
}

async function show(page, view) {
  await page.evaluate(next => {
    const editor = document.querySelector("#editor");
    if (editor && editor.open) editor.close();
    state = next;
    busy = false;
    selectedSpace = null;
    mode = null;
    actionPage = 0;
    render();
  }, view);
}

let uiMs = 0;
const timed = async fn => { const t0 = Date.now(); try { return await fn(); } finally { uiMs += Date.now() - t0; } };

async function playWith(ctx, space, fields) {
  return timed(async () => {
  await ctx.reload();
  return ctx.uiPost("/api/play", () => ctx.page.waitForFunction(([space, fields]) => {
    const editor = document.querySelector("#editor");
    if (!editor.open) {
      const tile = document.querySelector(`#actions button[data-space="${space}"]`);
      if (!tile) {
        const next = [...document.querySelectorAll("#actionNav button")]
          .find(button => button.textContent.trim() === "次へ");
        if (!next || next.disabled) throw new Error(`${space} is available`);
        next.click();
        return false;
      }
      if (tile.disabled) return false;
      tile.click();
      return false;
    }
    for (const [selector, value] of fields) {
      const control = document.querySelector(selector);
      if (!control || control.disabled) return false;
      control.value = value;
      control.dispatchEvent(new Event("input", {bubbles: true}));
      control.dispatchEvent(new Event("change", {bubbles: true}));
    }
    const confirm = document.querySelector("#confirm");
    if (!confirm || confirm.disabled) return false;
    confirm.click();
    return true;
  }, [space, fields]));
  });
}

async function playOk(ctx, space, fields) {
  const played = await playWith(ctx, space, fields);
  assert.equal(played.ok, true, played.text);
  return played.view;
}

async function reloadSave(ctx, saveText) {
  return timed(async () => {
  const response = await ctx.page.request.post(new URL("/api/load", BASE).href, {
    headers: {"content-type": "application/json"},
    data: saveText,
  });
  const body = await response.text();
  assert.equal(response.ok(), true, `/api/load: ${body.slice(0, 400)}`);
  const view = JSON.parse(body);
  await show(ctx.page, view);
  return view;
  });
}

async function replay(ctx, view, card, expected) {
  const raw = (await ctx.api("/api/save", {})).save_text;
  const before = JSON.parse(raw);
  assert.ok(before.game.log.integrity_hash);
  const restored = await reloadSave(ctx, raw);
  assert.deepEqual(restored.public, view.public);
  markers(restored, card, expected);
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
  view = await playOk(ctx, "lessons", [["#occupation", setup]]);
  if (card === "D044") {
    view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place"), quiet);
    const snapshot = view.public;
    const rejected = await ctx.page.request.post(new URL("/api/play", BASE).href, {
      data: {space: "meeting_place", detail: {PlayMinor: {card_id: card}}},
    });
    assert.equal(rejected.ok(), false, "one occupation is insufficient");
    const response = await ctx.page.request.get(new URL("/api/state", BASE).href);
    const restored = await response.json();
    assert.ok(response.ok());
    await show(ctx.page, restored);
    view = restored;
    assert.deepEqual(view.public, snapshot, "rejection is atomic");
    view = await driveUntil(ctx.api, view, v => ready(v, "lessons"), quiet);
    view = await playOk(ctx, "lessons", [["#occupation", second]]);
  } else {
    view = await driveUntil(ctx.api, view, v => ready(v, "fencing"), quiet);
    const fenced = await playWith(ctx, "fencing", [["#pastures", "1,2,6,7"]]);
    assert.equal(fenced.ok, true, fenced.text);
    view = fenced.view;
    assert.equal(owner(view).pastures[0].cells.length, 4);
    view = await driveUntil(ctx.api, view, v => ready(v, "sheep_market") &&
      v.public.animal_accumulations.sheep_market >= 2, quiet);
    const pile = view.public.animal_accumulations.sheep_market;
    const kept = Math.min(3, pile);
    const taken = await playWith(ctx, "sheep_market", [
      ["#animalPastures", owner(view).pastures[0].id + ":" + kept],
      ["#discard", String(pile - kept)],
    ]);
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
  view = await playOk(ctx, "meeting_place", [["#minor", card]]);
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
  console.log("BATCH23_UI_MS d044 " + uiMs);
  assert.deepEqual(ctx.errors, []);
}

for (const card of ["D044", "D045"]) {
  for (const late of [false, true]) {
    test(card + ": real browser play, fixed food markers, " + (late ? "R14 cap" : "early receipt") + " and canonical replay",
      {timeout: 300000}, t => prepare(t, card, late));
  }
}
