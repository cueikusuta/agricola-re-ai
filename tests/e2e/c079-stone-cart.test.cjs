"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start, nextRound,
} = require("./support/verify-batch16.cjs");

const noStonePick = v => {
  const space = ["day_laborer", "fishing", "grain_seeds", "clay_pit", "reed_bank", "forest", "copse", "grove"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
};

async function playOccupationAt(ctx, api, view, id, choose) {
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes(id),
    choose, 400);
  return playOccupation(ctx, id);
}

test("C079: Stone Cart places 1 stone on every remaining even round space and pays it at round start", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C079", {food: 20, wood: 10});
  const fill1 = setupOccupation("E2E_FILL_A_C079", {});
  const fill2 = setupOccupation("E2E_FILL_B_C079", {});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C079", "E2E_SETUP_C079", "E2E_FILL_A_C079", "E2E_FILL_B_C079"],
    definitions: {E2E_SETUP_C079: setup, E2E_FILL_A_C079: fill1, E2E_FILL_B_C079: fill2},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C079");
  view = await playOccupationAt(ctx, api, view, "E2E_FILL_A_C079", noStonePick);
  view = await playOccupationAt(ctx, api, view, "E2E_FILL_B_C079", noStonePick);
  assert.ok(view.public.players[0].played_cards.includes("E2E_FILL_B_C079"));

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, noStonePick, 400);
  view = await playMinor(ctx, "C079");
  assert.ok(view.public.players[0].played_cards.includes("C079"));

  const base = view.public.round;
  const schedule = view.public.players[0].round_space_deliveries ?? {};
  for (let round = base + 1; round <= 14; round++) {
    const entries = schedule[round] ?? [];
    if (round % 2 === 0) {
      assert.ok(entries.some(d => d.card_id === "C079" && JSON.stringify(d.payload).includes("stone")),
        `C079 places 1 stone on remaining even round ${round}`);
    } else {
      assert.ok(!entries.some(d => d.card_id === "C079"), `C079 places nothing on odd round ${round}`);
    }
  }

  let collected = 0;
  for (let step = 0; step < 8; step++) {
    const stoneBefore = view.public.players[0].supply.stone;
    view = await nextRound(api, view, noStonePick);
    assert.equal(view.public.players[0].supply.stone, stoneBefore + (view.public.round % 2 === 0 ? 1 : 0),
      `round ${view.public.round} start pays the C079 stone only on even rounds`);
    if (view.public.round % 2 === 0) collected++;
    if (view.public.round >= 14) break;
  }
  assert.ok(collected >= 2, "C079 paid stone at even round starts");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C079"));
  });
  assert.deepEqual(errors, []);
});
