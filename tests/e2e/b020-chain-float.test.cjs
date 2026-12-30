"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  advanceUntil, drive, fieldCount, idleAction, playMinor, playOccupation, readSavedGame, safeIdle, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B020: Chain Float reserves fields for rounds 8, 9 and 10 and offers a free plow at round 8", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B020", {wood: 3});
  const ctx = await start(t, {cardIds: ["B020", "E2E_SETUP_B020"], definitions: {E2E_SETUP_B020: setup}});
  const {page, errors, api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B020");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  const playRound = view.public.round;
  view = await playMinor(ctx, "B020");
  assert.ok(view.public.players[0].played_cards.includes("B020"));
  const saved = await readSavedGame(ctx);
  const deliveries = saved.public.players[0].round_space_deliveries;
  assert.deepEqual(Object.keys(deliveries ?? {}).sort((a, b) => Number(a) - Number(b)),
    [playRound + 7, playRound + 8, playRound + 9].map(String),
    "fields are placed on current-round + 7, +8 and +9");

  view = await advanceUntil(ctx, view,
    v => v.decision?.type === "a019_plow" || v.public.round >= playRound + 8, safeIdle, 400);
  assert.equal(view.public.round, playRound + 7, "the first free plow arrives at round 8");
  assert.equal(view.decision?.type, "a019_plow", "the owner chooses which free field to plow");
  const before = view.public.players[0];
  assert.equal(fieldCount(before), 0, "no field is plowed before the choice");
  const cell = view.decision.cells[0];

  await ctx.reload();
  const button = page.locator("#actions button", {hasText: `マス${cell}に畑`});
  await button.waitFor({state: "visible"});
  const resolved = await ctx.uiPost("/api/decision", () => button.click());
  assert.equal(resolved.ok, true, resolved.text);
  const after = resolved.view.public.players[0];
  assert.equal(fieldCount(after), 1, "the chosen cell becomes a field");
  assert.equal(after.supply.food, before.supply.food, "the reserved plow is free");
  const loadedAfterFirst = await saveReload(ctx, loaded => {
    assert.equal(fieldCount(loaded.public.players[0]), 1);
  });
  let current = loadedAfterFirst;
  for (const [index, expectedRound] of [[2, playRound + 8], [3, playRound + 9]]) {
    current = await advanceUntil(ctx, current,
      v => v.decision?.type === "a019_plow" && v.public.round === expectedRound, safeIdle, 300);
    assert.equal(current.public.round, expectedRound, "the next reserved round opens its free plow");
    assert.equal(current.decision?.type, "a019_plow");
    const nextCell = current.decision.cells[0];
    current = await api("/api/decision", {decision_id: current.decision.decision_id, a019_cell: nextCell});
    assert.equal(current.decision, null);
    assert.equal(fieldCount(current.public.players[0]), index, `field ${index} is plowed at round ${expectedRound}`);
  }
  await saveReload(ctx, loaded => {
    assert.equal(fieldCount(loaded.public.players[0]), 3);
  });
  assert.deepEqual(errors, []);
});
