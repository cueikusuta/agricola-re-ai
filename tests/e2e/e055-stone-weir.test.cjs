"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {prepare, playOccupation, saveReload, setupOccupation} = require("./support/verify.cjs");

const BONUS_BY_ACCUMULATED = {0: 4, 1: 3, 2: 2, 3: 1};

function noFishingAction(view) {
  const space = ["forest", "copse", "grove", "clay_pit", "reed_bank", "day_laborer", "grain_seeds", "farmland", "meeting_place"]
    .find(id => id !== "fishing" && view.legal.includes(id));
  if (!space) return null;
  if (space === "farmland") {
    const player = view.public.players[view.public.active_player];
    const cell = player.farm.findIndex(entry => entry.tile === "Empty");
    if (cell < 0) return null;
    return {space, detail: {Plow: {cell}}};
  }
  return {space, detail: "None"};
}

async function driveUntil(api, view, predicate) {
  let current = view;
  for (let step = 0; step < 80; step++) {
    if (current.decision) throw new Error(`unexpected decision ${current.decision.type}`);
    if (current.harvest) throw new Error("unexpected harvest while reaching the target state");
    if (predicate(current)) return current;
    const action = noFishingAction(current);
    assert.ok(action, `no setup action at round ${current.public.round}`);
    current = await api("/api/play", action);
  }
  throw new Error("did not reach the requested state in the step budget");
}

async function playWeirUi(ctx, view) {
  let current = view;
  for (let step = 0; step < 8 && !(current.legal.includes("meeting_place") && !current.decision); step++) {
    const action = noFishingAction(current);
    assert.ok(action, `a setup action is offered at round ${current.public.round}`);
    current = await ctx.api("/api/play", action);
  }
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await ctx.page.locator("#minor").selectOption("E055");
  const played = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  return played.view;
}

async function setupWeir(t) {
  const setup1 = setupOccupation("E2E_SETUP1_E055", {stone: 1});
  const setup2 = setupOccupation("E2E_SETUP2_E055", {});
  const ctx = await prepare(t, ["E055", setup1, setup2], ["E055", "E2E_SETUP1_E055", "E2E_SETUP2_E055"]);
  await ctx.reload();
  let view = await playOccupation(ctx.api, ctx.page, ctx, "E2E_SETUP1_E055");
  view = await driveUntil(ctx.api, view, v => v.legal.includes("lessons") && !v.decision);
  await ctx.reload();
  view = await playOccupation(ctx.api, ctx.page, ctx, "E2E_SETUP2_E055");
  return {ctx, view};
}

test("E055: Stone Weir adds 4/3/2/1 food for 0/1/2/3 accumulated Fishing food and nothing at 4+", {
  timeout: 240000,
}, async t => {
  await t.test("3 accumulated food adds 1 food, 4 or more adds none", async () => {
    const {ctx, view: afterSetup} = await setupWeir(t);
    let view = await playWeirUi(ctx, afterSetup);
    assert.equal(view.public.players[0].supply.stone, 0, "1 stone cost");
    view = await driveUntil(ctx.api, view, v => v.legal.includes("fishing") && !v.decision
      && (v.public.accumulations.fishing ?? 0) >= 3);
    const accumulated = view.public.accumulations.fishing ?? 0;
    assert.equal(accumulated, 3, "Fishing holds exactly 3 food after three rounds");
    const bonus = BONUS_BY_ACCUMULATED[accumulated] ?? 0;
    const before = view.public.players[0].supply;
    await ctx.reload();
    await ctx.openSpace("fishing");
    const fished = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
    assert.equal(fished.ok, true, fished.text);
    assert.equal(fished.view.public.players[0].supply.food, before.food + accumulated + bonus,
      "Fishing gives 3 food plus the E055 bonus 1");
    const preSave = await (await ctx.page.request.get(new URL("/api/state", ctx.page.url()).href)).json();
    const restored = await saveReload(ctx.page);
    assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
    assert.deepEqual(ctx.errors, []);
    await ctx.page.close();
  });

  await t.test("4 accumulated food adds no bonus", async () => {
    const {ctx, view: afterSetup} = await setupWeir(t);
    let view = await playWeirUi(ctx, afterSetup);
    view = await driveUntil(ctx.api, view, v => v.legal.includes("fishing") && !v.decision
      && (v.public.accumulations.fishing ?? 0) >= 4);
    const accumulated = view.public.accumulations.fishing ?? 0;
    assert.equal(accumulated, 4, "Fishing holds exactly 4 food after four rounds");
    assert.equal(BONUS_BY_ACCUMULATED[accumulated] ?? 0, 0);
    const before = view.public.players[0].supply;
    await ctx.reload();
    await ctx.openSpace("fishing");
    const fished = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
    assert.equal(fished.ok, true, fished.text);
    assert.equal(fished.view.public.players[0].supply.food, before.food + accumulated,
      "Fishing gives 4 food and no E055 bonus");
    const preSave = await (await ctx.page.request.get(new URL("/api/state", ctx.page.url()).href)).json();
    const restored = await saveReload(ctx.page);
    assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
    assert.deepEqual(ctx.errors, []);
    await ctx.page.close();
  });

  await t.test("Reed Bank does not trigger the fishing bonus", async () => {
    const {ctx, view: afterSetup} = await setupWeir(t);
    let view = await playWeirUi(ctx, afterSetup);
    view = await driveUntil(ctx.api, view, v => v.legal.includes("reed_bank") && !v.decision);
    const before = view.public.players[0].supply;
    await ctx.reload();
    await ctx.openSpace("reed_bank");
    const worked = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
    assert.equal(worked.ok, true, worked.text);
    assert.equal(worked.view.public.players[0].supply.food, before.food, "Reed Bank gives no food");
    const preSave = await (await ctx.page.request.get(new URL("/api/state", ctx.page.url()).href)).json();
    const restored = await saveReload(ctx.page);
    assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
    assert.deepEqual(ctx.errors, []);
    await ctx.page.close();
  });
});
