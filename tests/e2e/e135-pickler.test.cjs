"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, saveReload} = require("./support/verify.cjs");

function picklerWood(round) {
  const remaining = 15 - round;
  if (remaining >= 10) return 4;
  if (remaining >= 7) return 3;
  if (remaining >= 4) return 2;
  if (remaining >= 2) return 1;
  return 0;
}

async function playAtRound(t, round) {
  const ctx = await prepare(t, ["E135"], ["E135"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = ctx.view;
  if (round === 1) {
    view = await advanceUntil(api, view, v => v.legal.includes("lessons") && !v.decision);
  } else {
    view = await advanceUntil(api, view,
      v => v.public.round >= round && v.legal.includes("lessons") && !v.decision, 600);
  }
  await reload();
  assert.equal(view.public.round, round, `reached round ${round} exactly`);
  const before = view.public.players[0];
  const played = await playOccupation(api, page, ctx, "E135");
  const after = played.public.players[0];
  assert.ok(after.played_cards.includes("E135"));
  assert.equal(after.supply.wood, before.supply.wood + picklerWood(view.public.round),
    `round ${view.public.round} gives ${picklerWood(view.public.round)} wood`);
  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
  assert.deepEqual(errors, []);
  await page.close();
}

test("E135: Pickler gains wood by the number of complete unstarted rounds", {
  timeout: 300000,
}, async t => {
  await t.test("round 1 gives 4 wood", async () => {
    await playAtRound(t, 1);
  });
  await t.test("round 6 gives 3 wood", async () => {
    await playAtRound(t, 6);
  });
  await t.test("round 12 gives 1 wood", async () => {
    await playAtRound(t, 12);
  });
  await t.test("round 14 gives no wood", async () => {
    await playAtRound(t, 14);
  });
});

test("E135: the player(s) with the most vegetables score 3 points at the end of the game", {
  timeout: 300000,
}, async t => {
  const ctx = await prepare(t, ["E135"], ["E135"]);
  const {page, api, reload} = ctx;
  await reload();
  let view = await advanceUntil(api, ctx.view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  view = await playOccupation(api, page, ctx, "E135");
  view = await advanceUntil(api, view, v => v.public.finished, 800);
  assert.equal(view.public.finished, true);
  const bonusOf = seat => {
    const cats = view.standings.scores.find(score => score.player_id === seat).categories;
    return (cats.card_bonus ?? 0) + (cats.cross_player_card_bonus ?? 0);
  };
  assert.equal(bonusOf(0), 3, "E135 owner gets 3 points in the zero-vegetable tie");
  assert.equal(bonusOf(1), 3, "the other player ties for most vegetables and gets 3 points");
  await page.close();
});
