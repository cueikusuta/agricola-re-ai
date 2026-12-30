"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  finishHarvest, idle, loadSaveText, playMinor, saveReload, start,
} = require("./support/verify-batch7.cjs");

function rooms(player) {
  return player.farm.filter(cell => cell.tile === "Room").length;
}

async function reachR6(ctx, opening) {
  const {api, page} = ctx;
  let view = opening;
  const plowed = new Set();

  for (let step = 0; step < 80; step++) {
    if (view.decision) {
      assert.equal(view.decision.source_card, "E010");
      if (view.public.round === 6) break;
      assert.equal(view.public.round, 3);
      await ctx.reload();
      const result = await ctx.uiPost("/api/decision", () =>
        page.getByRole("button", {name: "食料1を得る", exact: true}).click());
      assert.equal(result.ok, true, result.text);
      view = result.view;
      continue;
    }
    if (view.harvest) {
      view = await finishHarvest(api, view);
      continue;
    }
    if (view.public.round > 6) {
      assert.ok(!plowed.has(6), "a real R6 owner Farmland action must offer E010");
      return {view, reason: "R6 Farmland not available before CPU"};
    }
    const player = view.public.players[0];
    const played = player.played_cards.includes("E010");
    if (!played && player.supply.reed >= 1 && view.legal.includes("meeting_place")) {
      view = await playMinor(ctx, "E010");
      continue;
    }
    if (played && [3, 6].includes(view.public.round) && !plowed.has(view.public.round)
      && view.legal.includes("farmland")) {
      const round = view.public.round;
      const cell = view.detail_hints.farmland.plow_cells[0];
      assert.ok(Number.isInteger(cell));
      view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
      plowed.add(round);
      continue;
    }
    let preferred;
    if (!played) preferred = ["reed_bank", "meeting_place", "forest"];
    else if (view.public.round === 5 && view.legal.includes("meeting_place")) preferred = ["meeting_place"];
    else if (player.supply.wood < 5) preferred = ["forest", "reed_bank", "day_laborer"];
    else if (player.supply.reed < 2) preferred = ["reed_bank", "forest", "day_laborer"];
    else preferred = ["meeting_place", "day_laborer", "fishing", "forest", "reed_bank"];
    const space = preferred.find(id => view.legal.includes(id));
    const action = space ? [space, "None"] : idle(view);
    assert.ok(action, "ordinary setup action");
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(view.public.round, 6);
  assert.equal(view.decision?.source_card, "E010");
  const owner = view.public.players[0];
  if (owner.supply.wood < 5 || owner.supply.reed < 2) {
    return {view, reason: "insufficient real room materials"};
  }
  assert.ok(Array.isArray(view.public.used), "ordinary occupied action spaces must be known");
  if (view.public.used.includes("farm_expansion")) {
    return {view, reason: "CPU occupied Farm Expansion"};
  }
  return {view, reason: null};
}

test("E010: Straw Hat R6 owner uses native room construction from the browser", {
  timeout: 240000,
}, async t => {
  const ctx = await start(t, {players: 2, cardIds: ["E010"]});
  const {api, page, errors} = ctx;
  let view;
  const reasons = [];
  // Try a bounded set of ordinary fixed deals. A setup can be unusable
  // because a CPU worker occupied a necessary space, not because the
  // candidate UI should omit a legal action. Do not retry eligible failures.
  for (let seed = ctx.seed; seed < ctx.seed + 24; seed++) {
    const opening = seed === ctx.seed ? ctx.view : await api("/api/new", {
      players: 2, seed, budget: 1, card_set: ctx.deal.card_set,
    });
    if (!opening.hand.includes("E010")) continue;
    const result = await reachR6(ctx, opening);
    if (result.reason) {
      reasons.push(`seed ${seed}: ${result.reason}`);
      continue;
    }
    view = result.view;
    break;
  }
  assert.ok(view, `no eligible R6 deal: ${reasons.join("; ")}`);
  assert.equal(view.public.round, 6);
  assert.equal(view.decision?.source_card, "E010");
  assert.equal(view.decision?.op?.op, "relocate_farmland_worker_or_food");
  assert.ok(view.decision.options.includes("farm_expansion"),
    `a legal room relocation must be offered: ${JSON.stringify({options: view.decision.options, used: view.public.used, supply: view.public.players[0].supply})}`);
  assert.ok(!view.decision.options.includes("farmland"), "the occupied space cannot be reused");
  const before = view.public.players[0];
  const cell = view.detail_hints.farm_expansion.room_cells[0];
  assert.ok(Number.isInteger(cell));
  assert.ok(before.supply.wood >= 5 && before.supply.reed >= 2);
  const saved = await api("/api/save", {});
  await loadSaveText(ctx, saved.save_text);
  await ctx.reload();
  await page.getByRole("button", {name: "移動して使う：部屋・厩", exact: true}).click();
  await page.locator("#rooms").fill(String(cell));
  await page.locator("#stables").fill("");
  const [request, response] = await Promise.all([
    page.waitForRequest(r => new URL(r.url()).pathname === "/api/decision" && r.method() === "POST"),
    page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
    page.locator("#confirm").click(),
  ]);
  const body = await response.text();
  assert.equal(response.ok(), true, body);
  const payload = request.postDataJSON();
  assert.deepEqual(payload.returning_home_response,
    {space: "farm_expansion", detail: {Build: {rooms: [cell], stables: []}}});
  const after = JSON.parse(body);
  assert.equal(after.public.round, 7);
  assert.equal(rooms(after.public.players[0]), rooms(before) + 1);
  assert.equal(after.public.players[0].supply.wood, before.supply.wood - 5);
  assert.equal(after.public.players[0].supply.reed, before.supply.reed - 2);
  await saveReload(ctx, loaded => {
    assert.deepEqual(loaded.public, after.public);
    assert.equal(loaded.public.round, 7);
  });
  assert.deepEqual(errors, []);
});
