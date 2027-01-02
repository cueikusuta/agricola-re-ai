"use strict";

const assert = require("node:assert/strict");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./verify-batch12.cjs");

const owner = v => v.public.players[0];
const markers = (v, seat = 0) => v.public.players[seat].round_space_deliveries ?? {};
const harvestRounds = new Set([4, 7, 9, 11, 13, 14]);
const quietSpaces = ["forest", "reed_bank", "grain_seeds", "vegetable_seeds",
  "western_quarry", "eastern_quarry", "copse", "grove"];
const quiet = v => {
  const space = quietSpaces.find(s => v.legal.includes(s));
  if (space) return [space, "None"];
  const field = v.detail_hints?.farmland?.plow_cells?.[0];
  return v.legal.includes("farmland") && Number.isInteger(field)
    ? ["farmland", {Plow: {cell: field}}] : null;
};
const setupQuiet = v => v.legal.includes("meeting_place") ? ["meeting_place", "None"]
  : quiet(v) ?? (v.legal.includes("day_laborer") ? ["day_laborer", "None"] : null);
const ready = v => !v.harvest && !v.decision && v.public.active_player === 0 &&
  v.public.workers_placed[0] === 0;

function schedule(card, good, animal, round) {
  return Array.from({length: 14 - round}, (_, i) => ({
    round: round + i + 1,
    payload: i % 2 === 0 ? {good: {good, amount: 1}} : {animal: {animal, amount: 1}},
  }));
}
function assertMarkers(v, card, expected) {
  const entries = markers(v);
  assert.deepEqual(Object.keys(entries).map(Number).sort((a,b)=>a-b), expected.map(x=>x.round));
  for (const due of expected) {
    const list = entries[String(due.round)];
    assert.equal(list.length, 1, "exactly one card reservation per actual future round");
    assert.equal(list[0].card_id, card);
    assert.deepEqual(list[0].payload, due.payload);
  }
  assert.deepEqual(Object.keys(markers(v, 1)), [], "no other-seat reservation");
}
async function saveChecked(ctx, view, card, expected) {
  const loaded = await saveReload(ctx, restored => {
    assert.deepEqual(restored.public, view.public, "canonical load does not re-deliver");
    assertMarkers(restored, card, expected);
  });
  assert.deepEqual(loaded.public, view.public);
  return loaded;
}
async function advanceOne(api, view) {
  const round = view.public.round;
  let current = view;
  for (let steps = 0; current.public.round === round && steps < 14; steps++) {
    assert.equal(current.decision, null, "ordinary scheduled receipt needs no unrelated input");
    if (current.harvest) current = await finishHarvest(api, current);
    else {
      const action = quiet(current);
      assert.ok(action, "resource-neutral legal action remains");
      current = await api("/api/play", {space: action[0], detail: action[1]});
    }
  }
  assert.equal(current.public.round, round + 1, "one actual round opening");
  return current;
}

async function runDelivery(t, {card, good, animal, late}) {
  // Only resource gains from explicitly played setup occupations. No animal,
  // field, hand, round marker, score or capacity injection at any stage.
  const setup = setupOccupation("E2E_SETUP_" + card, {food: 30, wood: 4});
  const second = setupOccupation("E2E_SECOND_" + card, {wood: 1});
  const third = setupOccupation("E2E_THIRD_" + card, {wood: 1});
  const isCesspit = card === "D040";
  const definitions = {[setup.id]: setup};
  if (!isCesspit) Object.assign(definitions, {[second.id]: second, [third.id]: third});
  const ctx = await start(t, {
    players: 2, cardIds: [card, ...Object.keys(definitions)], definitions,
  });
  const {api, page, errors} = ctx;
  let v = await playOccupation(ctx, setup.id);
  const wait = (x, pred) => driveUntil(api, x, y => ready(y) && pred(y), setupQuiet, 600);
  v = await wait(v, x => x.legal.includes("meeting_place") && x.hand.includes(card));
  const save = async () => (await api("/api/save", {})).save_text;
  const beforeReject = await save();
  const bad = await page.request.post(new URL("/api/play", page.url()).href, {
    data: {space: "meeting_place", detail: {PlayMinor: {card_id: card}}},
  });
  assert.equal(bad.ok(), false, "actual missing prerequisite rejects play");
  assert.equal(await save(), beforeReject, "rejected play is atomic");

  if (isCesspit) {
    for (let i = 0; i < 2; i++) {
      v = await wait(v, x => x.legal.includes("farmland"));
      const cell = v.detail_hints.farmland.plow_cells[0];
      v = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
      assert.equal(owner(v).farm.filter(c => c.tile?.Field).length, i + 1);
    }
  } else {
    for (const id of [second.id, third.id]) {
      v = await wait(v, x => x.legal.includes("lessons") && x.hand.includes(id));
      v = await playOccupation(ctx, id);
      assert.ok(owner(v).played_cards.includes(id));
    }
    assert.equal(owner(v).played_cards.length, 3);
  }
  v = await wait(v, x => x.legal.includes("meeting_place") && x.hand.includes(card) &&
    (!late || x.public.round === 14));
  const playRound = v.public.round;
  if (late) assert.equal(playRound, 14);
  else assert.ok(playRound <= 10, "multiple animal deliveries remain for overflow proof");
  const before = owner(v);
  const meetingFood = v.public.accumulations.meeting_place ?? 0;
  assert.equal(before.pet ?? null, null);
  assert.equal(before.pastures.length, 0);
  assert.ok(before.farm.every(c => !c.stable));
  const oldSupply = {...before.supply};
  v = await playMinor(ctx, card);
  const after = owner(v);
  assert.ok(after.played_cards.includes(card));
  assert.equal(v.hand.includes(card), false);
  assert.equal(after.card_points, before.card_points + (isCesspit ? -1 : 0));
  assert.equal(after.supply.wood, oldSupply.wood - (isCesspit ? 0 : 2));
  assert.equal(after.supply.food, oldSupply.food + meetingFood, "no immediate reserved food");
  assert.equal(after.supply.clay, oldSupply.clay, "no immediate reserved clay");
  assert.equal(after.pet ?? null, null, "no animal delivered on play round");
  assert.equal(v.public.round, playRound);
  const expected = schedule(card, good, animal, playRound);
  assertMarkers(v, card, expected);
  if (late) {
    assert.equal(expected.length, 0, "no placement past round 14");
    await saveChecked(ctx, v, card, []);
    assert.deepEqual(errors, []);
    return;
  }
  let acceptedAnimal = 0;
  let overflow = 0;
  for (let i = 0; i < expected.length; i++) {
    const due = expected[i], previous = owner(v), round = v.public.round;
    const previousFood = previous.supply.food;
    const previousClay = previous.supply.clay;
    const previousPet = previous.pet ?? null;
    const meals = harvestRounds.has(round) ? 4 : 0;
    assert.ok(previousFood >= meals, "ordinary stored food covers feeding, no pet cooking");
    v = await advanceOne(api, v);
    assert.equal(v.public.round, due.round);
    const received = owner(v);
    assert.equal(received.family, 2);
    assert.equal(received.supply.food, previousFood - meals +
      Number(due.payload.good?.good === "food"), "feeding-adjusted food receipt");
    assert.equal(received.supply.clay, previousClay +
      Number(due.payload.good?.good === "clay"), "exact clay receipt on its own round");
    if (due.payload.animal && previousPet === null) {
      acceptedAnimal++;
      assert.equal(received.pet, animal, "first animal fits the real free pet slot");
    } else {
      if (due.payload.animal) overflow++;
      assert.equal(received.pet ?? null, previousPet, "no phantom animal beyond legal capacity");
    }
    assert.equal(received.pastures.length, 0);
    assert.ok(received.farm.every(c => !c.stable && c.stable_animal == null));
    assertMarkers(v, card, expected.slice(i + 1));
    if (i === 1 || i === expected.length - 1) {
      v = await saveChecked(ctx, v, card, expected.slice(i + 1));
    }
  }
  assert.equal(acceptedAnimal, 1);
  assert.ok(overflow >= 1, "subsequent real reservation is consumed at full capacity");
  assert.equal(v.public.round, 14);
  assertMarkers(v, card, []);
  assert.deepEqual(errors, []);
}

module.exports = {runDelivery};
