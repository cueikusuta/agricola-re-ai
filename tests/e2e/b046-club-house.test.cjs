"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B046: Club House pays 3 wood and puts 1 food on the next 4 round spaces plus 1 stone on the 5th", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B046", {wood: 4, food: 14});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B046", "E2E_SETUP_B046"],
    definitions: {E2E_SETUP_B046: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B046");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const playedRound = view.public.round;
  const wood = view.public.players[0].supply.wood;
  view = await api("/api/play", {space: "meeting_place", detail: {PlayMinorChoice: {card_id: "B046", option: 0}}});
  assert.ok(view.public.players[0].played_cards.includes("B046"));
  assert.equal(view.public.players[0].supply.wood, wood - 3, "pays 3 wood for the played option");
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  const foodRounds = [1, 2, 3, 4].map(offset => playedRound + offset);
  const stoneRound = playedRound + 5;
  let lastRound = view.public.round;
  let lastFood = view.public.players[0].supply.food;
  let lastStone = view.public.players[0].supply.stone;
  let collected = 0;
  for (let step = 0; step < 400 && collected < 5; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.public.finished) break;
    if (view.harvest) {
      const family = view.public.players[0].family;
      const beforeFood = view.public.players[0].supply.food;
      const beforeStone = view.public.players[0].supply.stone;
      view = await finishHarvest(api, view);
      const round = view.public.round;
      const scheduledFood = foodRounds.includes(round) ? 1 : 0;
      const scheduledStone = round === stoneRound ? 1 : 0;
      assert.equal(view.public.players[0].supply.food, beforeFood + scheduledFood - family * 2,
        `round ${round} scheduled food is collected before feeding`);
      assert.equal(view.public.players[0].supply.stone, beforeStone + scheduledStone,
        `round ${round} scheduled stone collection`);
      collected = round >= stoneRound ? 5 : foodRounds.filter(r => r <= round).length;
      lastRound = round;
      lastFood = view.public.players[0].supply.food;
      lastStone = view.public.players[0].supply.stone;
      continue;
    }
    if (view.public.round !== lastRound) {
      const round = view.public.round;
      const scheduledFood = foodRounds.includes(round) ? 1 : 0;
      const scheduledStone = round === stoneRound ? 1 : 0;
      assert.equal(view.public.players[0].supply.food, lastFood + scheduledFood, `round ${round} food collection`);
      assert.equal(view.public.players[0].supply.stone, lastStone + scheduledStone, `round ${round} stone collection`);
      collected = round >= stoneRound ? 5 : foodRounds.filter(r => r <= round).length;
      lastRound = round;
      lastFood = view.public.players[0].supply.food;
      lastStone = view.public.players[0].supply.stone;
      continue;
    }
    const action = safe(view);
    assert.ok(action, `no safe action left at round ${view.public.round}`);
    const beforeFood = view.public.players[0].supply.food;
    const beforeStone = view.public.players[0].supply.stone;
    view = await api("/api/play", {space: action[0], detail: action[1]});
    if (view.public.round === lastRound && !view.harvest) {
      assert.equal(view.public.players[0].supply.food, beforeFood, `${action[0]} adds no food`);
      assert.equal(view.public.players[0].supply.stone, beforeStone, `${action[0]} adds no stone`);
    }
  }
  assert.equal(collected, 5, "four food round spaces and the 5th stone space all collect");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B046"));
    assert.equal(loaded.standings.scores[0].categories.cards, 1);
  });
  assert.deepEqual(errors, []);
});
