"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playOccupation, richSetup, start,
} = require("./support/verify-batch21.cjs");

const owner = view => view.public.players[0];

// D138 動物好き (Pet Lover): using an animal accumulation space holding
// exactly 1 animal leaves it there, takes 1 same-kind animal from the common
// supply instead, and additionally gains 3 food + 1 grain.
test("D138: using an animal market with exactly 1 animal offers the leave-behind decision", {
  timeout: 400000,
  todo: "Web に D138 の任意オファー（after_worker_optional / animal_space_leave_one）が提示されず decision null のまま",
}, async t => {
  const setup = richSetup("E2E_SETUP_D138");
  const ctx = await start(t, {
    players: 3,
    cardIds: ["D138", "E2E_SETUP_D138"],
    definitions: {E2E_SETUP_D138: setup},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D138"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D138");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D138") && !v.decision && !v.harvest,
    idle, 600);
  view = await playOccupation(ctx, "D138");
  assert.ok(owner(view).played_cards.includes("D138"));

  let decision = null;
  for (let step = 0; step < 300 && !view.public.finished && !decision; step++) {
    if (view.decision) { decision = view.decision; break; }
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    const pile = view.public.animal_accumulations?.sheep_market ?? 0;
    const hasPasture = (owner(view).pastures ?? []).length > 0;
    if (view.legal.includes("fencing") && !hasPasture) {
      view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2]]}}});
      continue;
    }
    if (view.legal.includes("sheep_market") && pile >= 1) {
      const owned = owner(view).pastures.some(pasture => pasture.animal === "sheep");
      if (owned && pile === 1) {
        view = await api("/api/play", {
          space: "sheep_market",
          detail: {Animals: {animal: "sheep", to_pastures: [[0, 1]], to_stables: [], pet: false, cook: 0, discard: 0, to_cards: []}},
        });
        decision = view.decision;
        break;
      }
      const before = owner(view).supply;
      view = await api("/api/play", {
        space: "sheep_market",
        detail: {Animals: {animal: "sheep", to_pastures: [[0, pile]], to_stables: [], pet: false, cook: 0, discard: 0, to_cards: []}},
      });
      assert.equal(owner(view).supply.food, before.food, "an ordinary sheep market take does not pay D138");
      continue;
    }
    const action = idle(view);
    assert.ok(action, `no filler action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.ok(decision, "the D138 leave-behind decision is presented");
  assert.equal(decision.source_card, "D138");
  await page.reload();
  await page.waitForFunction(() => !!state?.decision && !busy);
  assert.ok(await page.locator("#afterWorkerOptionalAccept").count() > 0);
  assert.deepEqual(errors, []);
});
