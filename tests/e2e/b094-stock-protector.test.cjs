"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

test("B094: Stock Protector gives 2 wood before Fencing and offers an immediate extra worker placement", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B094", {food: 20, wood: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B094", "E2E_SETUP_B094"],
    definitions: {E2E_SETUP_B094: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B094");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await playOccupation(ctx, "B094");
  assert.ok(view.public.players[0].played_cards.includes("B094"));

  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  const woodBefore = view.public.players[0].supply.wood;
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1]]}}});
  const woodAfter = view.public.players[0].supply.wood;
  assert.equal(woodAfter, woodBefore + 2 - 4, "2 wood granted before paying 4 fences");
  assert.equal(view.decision?.type, "b094_followup", "the B094 follow-up decision is offered");
  await page.reload();
  await page.waitForFunction(() => state?.decision?.type === "b094_followup" && !busy);
  assert.match(await page.locator("#notice").textContent(), /家畜警護/);
  const accept = page.locator("#actions").getByRole("button", {name: "もう1人配置する", exact: true});
  assert.equal(await accept.isVisible(), true);
  assert.equal(await page.locator("#actions").getByRole("button", {name: "辞退する", exact: true}).isVisible(), true);
  const resolved = await ctx.uiPost("/api/decision", () => accept.click());
  assert.equal(resolved.ok, true, resolved.text);
  assert.equal(resolved.view.decision, null, "accepting resolves the follow-up");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B094"));
  });
  assert.deepEqual(errors, []);
});
