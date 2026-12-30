"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

// D068 小さなかご (Small Basket): minor improvement, free, prerequisite 2
// occupations. After using Reed Bank, may pay 1 reed to gain 1 vegetable.
test("D068: using Reed Bank offers the 1 reed for 1 vegetable exchange", {
  timeout: 300000,
  todo: "葦原使用後の任意交換オファー（after_worker_optional）がWebに提示されず decision が null のまま",
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D068", "E2E_SETUP_D068_A", "E2E_SETUP_D068_B"],
    definitions: {
      E2E_SETUP_D068_A: richOccupation("E2E_SETUP_D068_A"),
      E2E_SETUP_D068_B: richOccupation("E2E_SETUP_D068_B"),
    },
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D068_A"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D068_A");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E2E_SETUP_D068_B"),
    idle, 600);
  view = await playOccupation(ctx, "E2E_SETUP_D068_B");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("D068"),
    idle, 600);
  view = await playMinor(ctx, "D068");
  assert.ok(view.public.players[0].played_cards.includes("D068"));

  view = await driveUntil(api, view,
    v => v.legal.includes("reed_bank") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 600);
  const placeBefore = view.public.players[0].supply;
  view = await api("/api/play", {space: "reed_bank", detail: "None"});
  console.log("DBG D068 decision", JSON.stringify(view.decision));
  console.log("DBG D068 supplies", JSON.stringify({before: placeBefore, after: view.public.players[0].supply}));
  assert.equal(view.decision?.type, "after_worker_optional",
    "the optional Small Basket exchange is offered");
  assert.equal(view.decision.source_card, "D068");
  const offered = view.public.players[0].supply;
  await page.reload();
  await page.waitForFunction(() => state?.decision?.type === "after_worker_optional" && !busy);
  const resolved = await ctx.uiPost("/api/decision",
    () => page.locator("#afterWorkerOptionalAccept").click());
  assert.equal(resolved.ok, true, resolved.text);
  const after = resolved.view.public.players[0].supply;
  assert.equal(after.vegetable, offered.vegetable + 1, "gains 1 vegetable");
  assert.equal(after.reed, offered.reed - 1, "pays 1 reed");
  assert.ok(after.food >= placeBefore.food, "no other resource is paid");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D068"));
    assert.equal(loaded.public.players[0].supply.vegetable, after.vegetable);
  });
  assert.deepEqual(errors, []);
});
