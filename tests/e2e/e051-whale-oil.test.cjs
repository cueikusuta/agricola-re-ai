"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, readSave, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

const PLAIN_OCCUPATION = id => ({id, kind: "occupation", cost: [], points: 0, effects: []});

// E051 鯨油 (Whale Oil): minor improvement, cost 1 wood. Each time Fishing is
// used, place 1 food on this card from the general supply. Before paying for
// an occupation, gain food equal to the food on this card (without removing).
test("E051: Fishing stacks food on the card and the next occupation copies it as food", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E051", "E2E_SETUP_E051_A", "E2E_SETUP_E051_B"],
    definitions: {
      E2E_SETUP_E051_A: richOccupation("E2E_SETUP_E051_A"),
      E2E_SETUP_E051_B: PLAIN_OCCUPATION("E2E_SETUP_E051_B"),
    },
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E051_A"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E051_A");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E051"),
    idle, 600);
  const woodBefore = view.public.players[0].supply.wood;
  view = await playMinor(ctx, "E051");
  assert.ok(view.public.players[0].played_cards.includes("E051"));
  assert.equal(view.public.players[0].supply.wood, woodBefore - 1, "pays 1 wood");

  view = await driveUntil(api, view,
    v => v.legal.includes("fishing") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 600);
  view = await api("/api/play", {space: "fishing", detail: "None"});
  let save = await readSave(ctx);
  assert.equal(save.game.public.card_accumulations?.["0"]?.["E051"]?.food, 1,
    "Fishing puts 1 food from the supply on Whale Oil");

  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E2E_SETUP_E051_B"),
    idle, 600);
  const foodBefore = view.public.players[0].supply.food;
  view = await playOccupation(ctx, "E2E_SETUP_E051_B");
  assert.equal(view.public.players[0].supply.food, foodBefore,
    "gains 1 food from the card then pays the 1-food occupation fee");
  save = await readSave(ctx);
  assert.equal(save.game.public.card_accumulations?.["0"]?.["E051"]?.food, 1,
    "the food on the card is copied, not consumed");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E051"));
    assert.ok(loaded.public.players[0].played_cards.includes("E2E_SETUP_E051_B"));
  });
  assert.deepEqual(errors, []);
});
