"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

const owner = view => view.public.players[0];
const roomCount = player => player.farm.filter(cell => cell.tile === "Room").length;

// D157 パーティー主催者 (Party Organizer): 4-player occupation, free, 0 points.
// The first other player to reach 5 people pays the owner 8 food; at scoring,
// 3 bonus points when the owner alone has 5 family members.
test("D157: a sole 5-person family scores the 3-point Party Organizer bonus", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["D157", "E2E_SETUP_D157"],
    definitions: {
      E2E_SETUP_D157: richOccupation("E2E_SETUP_D157", [], {wood: 30, reed: 15, food: 30}),
    },
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("D157"),
    idle, 400);
  view = await playOccupation(ctx, "D157");
  assert.ok(owner(view).played_cards.includes("D157"));
  assert.equal(view.standings.scores[0].categories.card_bonus, 0,
    "the sole-five bonus needs five family members");

  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E2E_SETUP_D157"),
    idle, 600);
  view = await playOccupation(ctx, "E2E_SETUP_D157");

  for (let step = 0; step < 900 && owner(view).family < 5; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (view.public.finished) break;
    const player = owner(view);
    if (roomCount(player) < 5 &&
      view.legal.includes("farm_expansion") &&
      (view.detail_hints?.farm_expansion?.room_cells ?? []).length > 0) {
      const cell = view.detail_hints.farm_expansion.room_cells[0];
      view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [cell], stables: []}}});
      continue;
    }
    if (player.family < 5 && roomCount(player) > player.family &&
      view.legal.includes("family_growth_with_room")) {
      view = await api("/api/play", {space: "family_growth_with_room", detail: "None"});
      continue;
    }
    const action = idle(view);
    assert.ok(action, `no filler action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(owner(view).family, 5, "the owner reaches 5 family members");
  const sole = view.public.players.slice(1).every(player => player.family < 5);
  assert.equal(view.standings.scores[0].categories.cross_player_card_bonus, sole ? 3 : 0,
    "only a sole 5-person family earns the 3 bonus points");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D157"));
    assert.equal(loaded.public.players[0].family, 5);
  });
  assert.deepEqual(errors, []);
});
