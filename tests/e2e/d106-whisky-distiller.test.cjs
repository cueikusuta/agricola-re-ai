"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start} =
  require("./support/verify-batch7.cjs");

const CARD = "D106";
const owner = v => v.public.players[0];
const quiet = v => {
  const space = ["reed_bank", "clay_pit", "forest", "western_quarry", "eastern_quarry", "grain_seeds"]
    .find(s => v.legal.includes(s));
  return space ? [space, "None"] : null;
};
const offerIndex = v => (v.free_action_hints?.future_round_placements ?? [])
  .findIndex(a => a.CardAnytime?.card_id === CARD);
const ready = v => v.public.active_player === 0 && !v.harvest && !v.decision;

function markers(view, expected) {
  const actual = Object.entries(owner(view).round_space_deliveries ?? {})
    .flatMap(([round, deliveries]) => deliveries
      .filter(d => d.card_id === CARD).map(d => ({round:Number(round), payload:d.payload})))
    .sort((a,b) => a.round - b.round);
  assert.deepEqual(actual, expected.map(round => ({round, payload:{good:{good:"food",amount:4}}})));
  assert.equal(view.public.players.slice(1).some(p =>
    Object.values(p.round_space_deliveries ?? {}).flat().some(d => d.card_id === CARD)), false);
}
async function take(ctx, view, expected) {
  const round = view.public.round;
  const index = offerIndex(view);
  assert.ok(index >= 0, "a real D106 free action is offered");
  const before = {...owner(view).supply};
  const points = owner(view).bonus_points;
  const workers = [...view.public.workers_placed];
  await ctx.reload();
  await ctx.page.locator("#free").click();
  await ctx.page.locator("#freeKind").selectOption("future-round:" + index);
  const label = await ctx.page.locator("#freeExchangeDetail").textContent();
  assert.match(label, /支払 麦1/);
  if (round <= 12) assert.match(label, new RegExp("ラウンド" + (round + 2) + "に食料4"));
  else assert.match(label, /予約なし/);
  const resolved = await ctx.uiPost("/api/free", () => ctx.page.locator("#confirm").click());
  assert.equal(resolved.ok, true, resolved.text);
  const after = resolved.view;
  assert.equal(after.public.round, round);
  assert.deepEqual(after.public.workers_placed, workers, "no worker used by free placement");
  assert.equal(owner(after).supply.grain, before.grain - 1);
  assert.equal(owner(after).supply.food, before.food, "no immediate food");
  assert.equal(owner(after).bonus_points, points, "D106 has no immediate point");
  markers(after, expected);
  return after;
}
async function replay(ctx, view, expected) {
  const before = JSON.parse((await ctx.api("/api/save", {})).save_text);
  const loaded = await saveReload(ctx, restored => {
    assert.deepEqual(restored.public, view.public);
    markers(restored, expected);
  });
  assert.ok(before.game.log.integrity_hash);
  assert.equal(JSON.parse((await ctx.api("/api/save", {})).save_text).game.log.integrity_hash,
    before.game.log.integrity_hash);
  return loaded;
}
async function nextRound(ctx, view, dueFood) {
  const round = view.public.round;
  const before = owner(view).supply.food;
  let feeding = 0;
  for (let i = 0; i < 30 && view.public.round === round; i++) {
    assert.equal(view.decision, null);
    if (view.harvest) {
      const p = view.harvest.preview.players[0];
      assert.equal(p.supply.food, before);
      feeding = p.family * 2;
      assert.ok(before >= feeding);
      view = await finishHarvest(ctx.api, view);
    } else {
      const action = quiet(view);
      assert.ok(action);
      view = await ctx.api("/api/play", {space:action[0], detail:action[1]});
    }
  }
  assert.equal(view.public.round, round + 1);
  assert.equal(owner(view).supply.food, before - feeding + dueFood,
    "only the scheduled food is released at this round start");
  return view;
}

test("D106: actual browser repeated payment, two-round delay, R12 delivery and R13/R14 overflow, save/replay", {
  timeout: 480000,
}, async t => {
  const setup = "E2E_SETUP_D106";
  const ctx = await start(t, {players:2, cardIds:[CARD,setup],
    definitions:{[setup]:setupOccupation(setup,{food:30,grain:6})}});
  let view = await driveUntil(ctx.api, ctx.view, v => ready(v) &&
    v.public.workers_placed[0] === 0 && v.legal.includes("lessons"), quiet);
  view = await playOccupation(ctx, setup);
  view = await driveUntil(ctx.api, view, v => ready(v) &&
    v.public.workers_placed[0] === 0 && v.legal.includes("lessons"), quiet);
  view = await playOccupation(ctx, CARD);
  assert.ok(owner(view).played_cards.includes(CARD));
  view = await driveUntil(ctx.api, view, v => ready(v) && offerIndex(v) >= 0, quiet);
  const round = view.public.round;
  assert.ok(round <= 10);
  view = await take(ctx, view, [round+2]);
  view = await take(ctx, view, [round+2,round+2]);
  view = await replay(ctx, view, [round+2,round+2]);
  view = await nextRound(ctx, view, 0);
  markers(view, [round+2,round+2]);
  view = await nextRound(ctx, view, 8);
  markers(view, []);
  view = await replay(ctx, view, []);

  view = await driveUntil(ctx.api, view, v => ready(v) && v.public.round === 12 &&
    offerIndex(v) >= 0, quiet);
  assert.equal(view.public.round, 12);
  view = await take(ctx, view, [14]);
  view = await nextRound(ctx, view, 0);
  view = await driveUntil(ctx.api, view, v => ready(v) && v.public.round === 13 &&
    offerIndex(v) >= 0, quiet);
  assert.equal(view.public.round, 13);
  view = await take(ctx, view, [14]);
  view = await replay(ctx, view, [14]);
  view = await nextRound(ctx, view, 4);
  markers(view, []);
  view = await driveUntil(ctx.api, view, v => ready(v) && v.public.round === 14 &&
    offerIndex(v) >= 0, quiet);
  assert.equal(view.public.round, 14);
  // Spending all remaining grain in R14 is legal but creates no off-board
  // reservation. The free action disappears once the printed cost is unavailable.
  assert.ok(owner(view).supply.grain > 0);
  for (let i = 0; i < 50 && owner(view).supply.grain > 0; i++) view = await take(ctx, view, []);
  assert.equal(owner(view).supply.grain, 0);
  assert.equal(offerIndex(view), -1);
  await replay(ctx, view, []);
  assert.deepEqual(ctx.errors, []);
});
