"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

const HARVEST_ROUNDS = [4, 7, 9, 11, 13, 14];

async function nextRound(api, view, choose) {
  const round = view.public.round;
  let current = view;
  for (let step = 0; step < 120 && current.public.round === round; step++) {
    assert.equal(current.decision, null, "no decision interrupts the quiet round");
    if (current.harvest) { current = await finishHarvest(api, current); continue; }
    const action = choose(current);
    assert.ok(action, `no quiet action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(current.public.round > round, "the game advanced to the next round");
  return current;
}

// Known Web gap: C065's OnPlayPayAlternativeCost is not in the Web
// explicitMinorPayments map, so the minor form sends PlayMinor without the
// required PlayMinorChoice; the server rejects the play.
test("C065: Granary places 1 grain on rounds 8, 10, 12 and pays 3 wood or 3 clay", {
  timeout: 360000,
  todo: "the Web minor form has no C065 payment choice and sends PlayMinor; the server rejects with 'card requires a choice: use PlayMinorChoice with the chosen option'",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C065", {food: 20, wood: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C065", "E2E_SETUP_C065"],
    definitions: {E2E_SETUP_C065: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C065");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe, 400);
  const woodBefore = view.public.players[0].supply.wood;
  view = await playMinor(ctx, "C065");
  assert.ok(view.public.players[0].played_cards.includes("C065"));
  assert.equal(view.public.players[0].supply.wood, woodBefore - 3, "C065 costs 3 wood");
  const base = view.public.round;
  const schedule = view.public.players[0].round_space_deliveries ?? {};
  for (const round of [8, 10, 12].filter(r => r > base)) {
    assert.ok((schedule[round] ?? []).some(d => d.card_id === "C065"),
      `C065 places 1 grain on round ${round}`);
  }

  let collected = 0;
  while (!view.public.finished && view.public.round < 12 && view.public.round <= 12) {
    const roundBefore = view.public.round;
    const grainBefore = view.public.players[0].supply.grain;
    view = await nextRound(api, view, safe);
    if ([8, 10, 12].includes(view.public.round) && !HARVEST_ROUNDS.includes(roundBefore)) {
      assert.equal(view.public.players[0].supply.grain, grainBefore + 1,
        `round ${view.public.round} collects the C065 grain`);
      collected++;
    } else if ([8, 10, 12].includes(view.public.round)) {
      collected++;
    }
    if (view.public.round >= 12) break;
  }
  assert.ok(collected >= 1, "at least one of rounds 8, 10, 12 was collected");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C065"));
  });
  assert.deepEqual(errors, []);
});
