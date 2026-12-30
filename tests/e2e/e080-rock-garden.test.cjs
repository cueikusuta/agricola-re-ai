"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {finishHarvest} = require("./optional-choice-helpers.cjs");
const {fieldCount, prepare, saveReload} = require("./support/verify.cjs");

const HARVEST_ROUNDS = new Set([4, 7, 9, 11, 13, 14]);
const FILLER_SPACES = [
  "day_laborer",
  "fishing",
  "clay_pit",
  "reed_bank",
  "forest",
  "resource_market",
  "traveling_players",
  "hollow",
  "copse",
  "grove",
];

async function advanceHarvest(api, view) {
  let current = view;
  while (current.harvest) {
    current = await finishHarvest(api, current);
  }
  return current;
}

async function takeFiller(api, view) {
  const space = FILLER_SPACES.find(id => view.legal.includes(id));
  assert.ok(space, `no legal filler space at round ${view.public.round}`);
  return api("/api/play", {space, detail: "None"});
}

async function finishRound(api, view) {
  let current = view;
  const startRound = current.public.round;
  for (let step = 0; step < 16; step++) {
    current = await advanceHarvest(api, current);
    if (current.public.finished || current.public.round !== startRound) return current;
    current = await takeFiller(api, current);
  }
  throw new Error(`round ${startRound} did not finish`);
}

test("E080: Rock Garden shows stone sow hint, rejects grain, sows stone via UI, harvests twice, and survives save/load", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E080"], ["E080"], 2);
  const {page, errors, api, reload} = ctx;

  // Play E080 through the normal Minor Improvement action on Meeting Place.
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E080");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);

  let view = played.view;
  const afterPlayOwner = view.public.players[0];
  assert.ok(afterPlayOwner.played_cards.includes("E080"));
  assert.equal(afterPlayOwner.card_fields.length, 1);
  assert.equal(afterPlayOwner.card_fields[0].spec.card_id, "E080");
  assert.equal(afterPlayOwner.card_fields[0].spec.counts_as_fields, 1);
  assert.equal(afterPlayOwner.card_fields[0].spec.plants_as_fields, 3);
  assert.deepEqual(afterPlayOwner.card_fields[0].spec.allowed_crops, ["stone"]);
  assert.equal(afterPlayOwner.card_fields[0].spec.sow_harvest_like, "like_vegetable");
  assert.equal(afterPlayOwner.card_fields[0].spec.is_farmyard_tile, false);
  assert.deepEqual(afterPlayOwner.card_fields[0].slots, [null, null, null]);
  assert.equal(
    view.legal.includes("grain_utilization"),
    false,
    "Sow stays unreachable with no stone, grain, vegetable, or baking card",
  );

  // Acquire one normal farmyard field, real grain, and real stone (targeting
  // up to 3, settling for >=1 on round 9+ so two harvests remain possible).
  let sowed = false;
  let sowCount = 0;
  let afterSow = null;
  let sowRound = 0;
  let baseStone = 0;
  for (let step = 0; step < 120 && !sowed; step++) {
    view = await advanceHarvest(api, view);
    if (view.public.finished) break;
    assert.equal(view.decision, null, `unexpected pending decision: ${JSON.stringify(view.decision)}`);
    const owner = view.public.players[0];
    const hasField = fieldCount(owner) >= 1;
    const hasGrain = owner.supply.grain >= 1;
    const stone = owner.supply.stone;
    const round = view.public.round;

    const readyToSow =
      hasField &&
      hasGrain &&
      stone >= 1 &&
      HARVEST_ROUNDS.has(round) &&
      round <= 13 &&
      (stone >= 3 || round >= 9) &&
      view.legal.includes("grain_utilization");

    if (readyToSow) {
      await reload();
      await ctx.openSpace("grain_utilization");
      const hintText = await page.locator("#detailHint").textContent();
      assert.match(hintText, /石をまける畑: 15:石材,16:石材,17:石材/);

      // Reject grain on E080 even though player 0 holds real grain and has an
      // empty normal farmyard field.
      const beforeReject = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
      await page.locator("#plants").fill("15:小麦");
      const rejected = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
      assert.equal(rejected.ok, false, "grain on E080 must be rejected");
      assert.equal(rejected.status, 400);
      await page.waitForFunction(() => !busy);
      const afterReject = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
      assert.deepEqual(
        afterReject.public.players[0].supply,
        beforeReject.public.players[0].supply,
      );
      assert.deepEqual(
        afterReject.public.players[0].card_fields,
        beforeReject.public.players[0].card_fields,
      );

      // Sow stone on 1..3 slots via the UI Japanese input parser ("石材").
      const roundBeforeSow = view.public.round;
      sowCount = Math.min(3, stone);
      const plantsText = [15, 16, 17].slice(0, sowCount).map(cell => `${cell}:石材`).join(",");
      await page.locator("#plants").fill(plantsText);
      const sowResp = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
      assert.equal(sowResp.ok, true, sowResp.text);

      afterSow = sowResp.view;
      view = afterSow;
      sowRound = roundBeforeSow;
      // The server may also execute player 1's turn immediately after player 0's
      // sow, which can trigger the harvest field phase (and feeding phase) right
      // away. Validate either remaining=2 (pre-harvest) or remaining=1 (harvest
      // already fired for roundBeforeSow).
      const ownerAfterSow = afterSow.public.players[0];
      const harvestRanOnSow =
        Boolean(afterSow.harvest) ||
        afterSow.public.round > roundBeforeSow ||
        afterSow.public.finished;
      if (!harvestRanOnSow) {
        assert.equal(ownerAfterSow.supply.grain, beforeReject.public.players[0].supply.grain);
      }
      const slotsNow = ownerAfterSow.card_fields[0].slots;
      const expectedAfterSowRem = harvestRanOnSow ? 1 : 2;
      for (let i = 0; i < 3; i++) {
        assert.deepEqual(
          slotsNow[i],
          i < sowCount ? {crop: "stone", remaining: expectedAfterSowRem} : null,
        );
      }
      assert.equal(
        ownerAfterSow.supply.stone,
        harvestRanOnSow
          ? beforeReject.public.players[0].supply.stone
          : beforeReject.public.players[0].supply.stone - sowCount,
      );
      baseStone = beforeReject.public.players[0].supply.stone;
      sowed = true;
      break;
    }

    if (!hasField && view.legal.includes("farmland")) {
      const cells = view.detail_hints?.farmland?.plow_cells || [];
      if (cells.length) {
        view = await api("/api/play", {space: "farmland", detail: {Plow: {cell: cells[0]}}});
        continue;
      }
    }
    if (!hasGrain && view.legal.includes("grain_seeds")) {
      view = await api("/api/play", {space: "grain_seeds", detail: "None"});
      continue;
    }
    if (stone < 3) {
      const quarry = ["western_quarry", "eastern_quarry"].find(q =>
        view.legal.includes(q) && (view.public.accumulations?.[q] || 0) >= 1,
      );
      if (quarry) {
        view = await api("/api/play", {space: quarry, detail: "None"});
        continue;
      }
    }
    view = await takeFiller(api, view);
  }

  assert.equal(sowed, true, "did not reach a legal stone sow on a harvest round");

  // Complete first harvest round (if sowing did not already complete it).
  if (view.harvest || (view.public.round === sowRound && !view.public.finished)) {
    view = await finishRound(api, view);
  }
  const h1Owner = view.public.players[0];
  assert.equal(h1Owner.supply.stone, baseStone, "first harvest returns 1 stone per occupied slot");
  for (let i = 0; i < 3; i++) {
    assert.deepEqual(
      h1Owner.card_fields[0].slots[i],
      i < sowCount ? {crop: "stone", remaining: 1} : null,
    );
  }

  // Save -> load round-trip via the real UI file upload preserves card_fields
  // and supply identically.
  await reload();
  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].card_fields, preSave.public.players[0].card_fields);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply);
  view = restored.view;

  // Advance to the next harvest round and finish it so the second harvest
  // depletes every occupied slot.
  let h2Done = false;
  for (let step = 0; step < 32 && !h2Done; step++) {
    view = await advanceHarvest(api, view);
    if (view.public.finished) break;
    if (HARVEST_ROUNDS.has(view.public.round)) {
      view = await finishRound(api, view);
      h2Done = true;
      break;
    }
    view = await finishRound(api, view);
  }
  const h2Owner = view.public.players[0];
  assert.equal(h2Done || view.public.finished, true, "second harvest did not complete");
  assert.equal(h2Owner.supply.stone, baseStone + sowCount, "second harvest depletes all sown slots");
  assert.deepEqual(h2Owner.card_fields[0].slots, [null, null, null]);
  assert.deepEqual(errors, []);
});
