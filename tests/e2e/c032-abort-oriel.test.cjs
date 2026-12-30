"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["day_laborer", "fishing", "reed_bank", "clay_pit", "grain_seeds", "forest"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

function fillerCard(id) {
  return {id, kind: "occupation", cost: [], points: 0, effects: []};
}

async function playNHumanCards(ctx, view, ids) {
  const {api} = ctx;
  for (const id of ids) {
    view = await driveUntil(api, view,
      v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
        v.public.active_player === 0 && !v.decision && !v.harvest &&
        v.hand.includes(id), quietPick, 500);
    view = await playOccupation(ctx, id);
  }
  return view;
}

test("C032: Abort Oriel can be played while every player has at most 4 cards in play", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C032", {food: 20, clay: 5});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C032", "E2E_SETUP_C032", "E2E_FILL1", "E2E_FILL2", "E2E_FILL3"],
    definitions: {
      E2E_SETUP_C032: setup,
      E2E_FILL1: fillerCard("E2E_FILL1"),
      E2E_FILL2: fillerCard("E2E_FILL2"),
      E2E_FILL3: fillerCard("E2E_FILL3"),
    },
  });
  const {api, errors} = ctx;
  let view = await playNHumanCards(ctx, ctx.view,
    ["E2E_SETUP_C032", "E2E_FILL1", "E2E_FILL2", "E2E_FILL3"]);
  const before = view.public.players[0].played_cards.length;
  assert.ok(before >= 4, "the owner has 4 cards in play");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 500);
  view = await playMinor(ctx, "C032");
  assert.ok(view.public.players[0].played_cards.includes("C032"));
  assert.equal(view.standings.scores[0].categories.card_bonus, 0);

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C032"));
    const rooms = loaded.public.players[0].farm.filter(c => c.tile === "Room").length;
    assert.ok(rooms >= 2);
  });
  assert.deepEqual(errors, []);
});

test("C032: Abort Oriel is rejected once a player has 5 cards in play", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C032B", {food: 20, clay: 5});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C032", "E2E_SETUP_C032B", "E2E_FILL1B", "E2E_FILL2B", "E2E_FILL3B", "E2E_FILL4B"],
    definitions: {
      E2E_SETUP_C032B: setup,
      E2E_FILL1B: fillerCard("E2E_FILL1B"),
      E2E_FILL2B: fillerCard("E2E_FILL2B"),
      E2E_FILL3B: fillerCard("E2E_FILL3B"),
      E2E_FILL4B: fillerCard("E2E_FILL4B"),
    },
  });
  const {api, errors} = ctx;
  let view = await playNHumanCards(ctx, ctx.view,
    ["E2E_SETUP_C032B", "E2E_FILL1B", "E2E_FILL2B", "E2E_FILL3B", "E2E_FILL4B"]);
  assert.ok(view.public.players[0].played_cards.length >= 5, "the owner has 5 cards in play");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 500);
  const rejected = await api("/api/play", {
    space: "meeting_place", detail: {PlayMinor: {card_id: "C032"}},
  }).then(() => null, error => error);
  assert.ok(rejected, "playing C032 with 5 cards in play must be rejected");
  assert.equal(view.decision, null);
  assert.deepEqual(errors, []);
});
