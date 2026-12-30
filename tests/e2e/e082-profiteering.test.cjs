"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");
const {finishHarvestApi, loadSaveText} = require("./support/verify-batch2.cjs");

// Web failure: the +1 food on play works, but the optional post-Day-Laborer
// exchange of 1 building resource for another (PostSpaceBuildingExchanges)
// has no Web route or control; using Day Laborer completes without offering it.
test("E082: Profiteering exchanges 1 building resource for another after Day Laborer", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E082", {wood: 1});
  const ctx = await prepare(t, ["E082", setup], ["E082", "E2E_SETUP_E082"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_E082");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E082");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  view = await advanceUntil(api, played.view, v => v.legal.includes("day_laborer") && !v.decision);
  await reload();
  await ctx.openSpace("day_laborer");
  const worked = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(worked.ok, true, worked.text);
  assert.equal(worked.view.decision?.type, "e082_exchange");
  const before = worked.view.public.players[0].supply;
  const exchanged = await ctx.uiPost("/api/decision", () => page.locator("#e082Option_0").click());
  assert.equal(exchanged.ok, true, exchanged.text);
  const after = exchanged.view.public.players[0].supply;
  assert.equal(after.wood, before.wood - 1);
  assert.equal(after.clay, before.clay + 1);
  assert.deepEqual(errors, []);
});

const HARVEST_ROUNDS = [4, 7, 9, 11, 13];
const SAFE_IDLE = [
  "fishing", "grain_seeds", "clay_pit", "reed_bank", "resource_market",
  "western_quarry", "eastern_quarry", "traveling_players", "hollow", "copse",
  "grove", "forest",
];
const remainingWorkers = view => (view.public.work_quota?.[0] ?? 0)
  - (view.public.workers_placed?.[0] ?? 0);
const safeIdle = view => SAFE_IDLE.find(id => view.legal.includes(id));
const othersFinished = view => view.public.work_quota.every((quota, index) =>
  index === 0 || view.public.workers_placed?.[index] === quota);

async function driveWithoutDayLaborer(api, view, done, maxSteps = 240) {
  let current = view;
  for (let step = 0; step < maxSteps; step++) {
    if (current.harvest) {
      current = await finishHarvestApi(api, current);
      continue;
    }
    if (current.decision) throw new Error(`unexpected decision ${current.decision.type}`);
    if (done(current)) return current;
    if (current.public.finished) throw new Error("game finished before the final harvest worker");
    const space = safeIdle(current);
    assert.ok(space, `no safe idle action at round ${current.public.round}`);
    current = await api("/api/play", {space, detail: "None"});
  }
  throw new Error("could not reach a harvest round with the final worker left");
}

test("E082: a genuinely final Day Laborer offers the exchange, blocks an intermediate save, and replays after manual harvest", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E082_LAST", {wood: 1});
  const ctx = await prepare(t, ["E082", "B022", setup],
    ["E082", "B022", "E2E_SETUP_E082_LAST"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_E082_LAST");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E082");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);

  const ready = v => HARVEST_ROUNDS.includes(v.public.round)
    && remainingWorkers(v) === 2
    && v.legal.includes("meeting_place")
    && v.legal.includes("day_laborer");
  let turn = await driveWithoutDayLaborer(api, played.view, ready);

  // B022 immediately adds a third placement for this round, so the human's
  // third placement is the last placement of the harvest round even though
  // seat 0 moves first in the two-player turn order.
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("B022");
  const boots = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(boots.ok, true, boots.text);
  assert.equal(remainingWorkers(boots.view), 2, "B022 adds one placement this round");
  assert.ok(boots.view.legal.includes("day_laborer"), "the Day Laborer stays open");
  const first = safeIdle(boots.view);
  assert.ok(first, `no non-Day-Laborer action at round ${boots.view.public.round}`);
  const lastWorker = await api("/api/play", {space: first, detail: "None"});
  assert.equal(lastWorker.public.round, turn.public.round);
  assert.equal(remainingWorkers(lastWorker), 1);
  assert.ok(lastWorker.legal.includes("day_laborer"), "the Day Laborer is the last worker");
  assert.ok(othersFinished(lastWorker), "every other seat has already placed every worker");

  await reload();
  await ctx.openSpace("day_laborer");
  const worked = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(worked.ok, true, worked.text);
  assert.equal(worked.view.decision?.type, "e082_exchange",
    "the exchange is offered after the final worker triggers the harvest");
  const blocked = await page.request.post(new URL("/api/save", page.url()).href, {data: {}});
  assert.equal(blocked.status(), 400, "an intermediate post-work harvest save is refused");

  const invalid = await page.request.post(new URL("/api/decision", page.url()).href, {
    data: {decision_id: worked.view.decision.decision_id, option_index: 99},
  });
  assert.equal(invalid.status(), 400, "an invalid E082 choice is rejected without applying");
  const beforeWork = lastWorker.public.players[0].supply;
  const exchanged = await ctx.uiPost("/api/decision", () => page.locator("#e082Option_0").click());
  assert.equal(exchanged.ok, true, exchanged.text);
  assert.equal(exchanged.view.harvest?.phase, "feeding");
  const preview = exchanged.view.harvest.preview.players[0].supply;
  assert.equal(preview.wood, beforeWork.wood - 1);
  assert.equal(preview.clay, beforeWork.clay + 1);

  await reload();
  const confirmHarvest = async () => {
    await page.locator("#actions").getByRole("button", {name: "収穫の詳細を指定"}).click();
    return ctx.uiPost("/api/harvest", () => page.locator("#confirm").click());
  };
  const breeding = await confirmHarvest();
  assert.equal(breeding.view.harvest?.phase, "breeding");
  const next = await confirmHarvest();
  assert.equal(next.view.harvest, null);
  const harvestRound = lastWorker.public.round;
  assert.equal(next.view.public.round, harvestRound + 1);
  const finalSupply = next.view.public.players[0].supply;
  assert.equal(finalSupply.wood, beforeWork.wood - 1, "the exchange applies once");
  assert.equal(finalSupply.clay, beforeWork.clay + 1, "the exchange applies once");

  const saved = await api("/api/save", {});
  const loaded = await loadSaveText(ctx, saved.save_text);
  assert.equal(loaded.public.round, next.view.public.round);
  assert.deepEqual(loaded.public.players[0].supply, next.view.public.players[0].supply);
  assert.equal(loaded.decision, null);
  assert.equal(loaded.harvest, null);
  assert.deepEqual(errors, []);
});
