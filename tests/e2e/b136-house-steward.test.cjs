"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds", "meeting_place"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("B136: House Steward gains 4 wood at round 6 and 3 bonus points for most rooms", {
  timeout: 300000,
}, async t => {
  const setupA = setupOccupation("E2E_SETUP_B136_A", {food: 20, wood: 30, reed: 15});
  const setupB = setupOccupation("E2E_SETUP_B136_B", {food: 20, wood: 30, reed: 15});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B136", "E2E_SETUP_B136_A", "E2E_SETUP_B136_B"],
    definitions: {E2E_SETUP_B136_A: setupA, E2E_SETUP_B136_B: setupB},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B136_A");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playOccupation(ctx, "E2E_SETUP_B136_B");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && v.public.round === 6 &&
      !v.decision && !v.harvest, quietPick, 600);
  const woodBefore = view.public.players[0].supply.wood;
  view = await playOccupation(ctx, "B136");
  assert.ok(view.public.players[0].played_cards.includes("B136"));
  assert.equal(view.public.players[0].supply.wood, woodBefore + 4,
    "B136 pays 4 wood when 9 rounds remain (round 6)");

  let guard = 0;
  while (!view.public.finished && guard++ < 700) {
    assert.equal(view.decision, null, "no unexpected decision during the full game");
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    const player = view.public.players[0];
    const rooms = view.detail_hints?.farm_expansion?.room_cells ?? [];
    if (view.legal.includes("farm_expansion") && rooms.length > 0 &&
        player.supply.wood >= 5 && player.supply.reed >= 2) {
      const count = Math.min(3, rooms.length, Math.floor(player.supply.wood / 5), Math.floor(player.supply.reed / 2));
      if (count > 0) {
        view = await api("/api/play", {
          space: "farm_expansion",
          detail: {Build: {rooms: rooms.slice(0, count), stables: []}},
        });
        continue;
      }
    }
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(view.public.finished, true, "the game reached its end");
  const roomCounts = view.public.players.map(p => p.farm.filter(cell => cell.tile === "Room").length);
  assert.ok(roomCounts[0] > roomCounts[1] && roomCounts[0] > roomCounts[2],
    `the owner has the most rooms: ${roomCounts.join("/")}`);
  assert.equal(view.standings.scores[0].categories.card_bonus, 3,
    "B136 awards 3 bonus points for most rooms");

  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].played_cards.includes("B136"), true);
  });
  assert.deepEqual(errors, []);
});
