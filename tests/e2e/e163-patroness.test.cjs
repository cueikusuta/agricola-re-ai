"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

// Web failure: after Patroness and another occupation, the server returns 200 with
// no choose_gain decision and silently adds 1 wood instead of offering
// wood / clay / reed / stone.
test("E163: Patroness offers a building resource choice after playing a later occupation", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E163", {});
  const ctx = await prepare(t, ["E163", setup], ["E163", "E2E_SETUP_E163"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E163");
  view = await advanceUntil(api, view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  const played = await playOccupation(api, page, ctx, "E2E_SETUP_E163");
  assert.equal(played.decision?.type, "choose_gain");
  const before = played.public.players[0].supply;
  const chosen = await ctx.uiPost("/api/decision", () => page.locator("#chooseGainOption_1").click());
  assert.equal(chosen.ok, true, chosen.text);
  const after = chosen.view.public.players[0].supply;
  assert.equal(after.clay, before.clay + 1);
  assert.deepEqual(errors, []);
});
