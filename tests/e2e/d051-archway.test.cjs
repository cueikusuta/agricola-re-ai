"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start} =
  require("./support/verify-batch7.cjs");
const {openHarvestEditor, confirmHarvestUi} = require("./support/verify-batch15.cjs");

const CARD = "D051";
const SETUP = "E2E_SETUP_D051_ARCHWAY";
const owner = v => v.public.players[0];
const idle = v => {
  const space = ["forest", "clay_pit", "reed_bank", "grain_seeds", "day_laborer", "fishing"]
    .find(s => v.legal.includes(s));
  return space ? [space, "None"] : null;
};
const ready = (v, space) => v.public.active_player === 0 && !v.decision && !v.harvest && v.legal.includes(space);

for (const accept of [true, false]) {
  test("D051: real Archway action and R4 " + (accept ? "same-worker vacant-space relocation" : "owner decline") +
    " before manual harvest and replay", {timeout: 180000}, async t => {
    // Production D051 definition, normal legal deal; only setup resources
    // come from a test occupation. No farm, pending or replay-state injection.
    const ctx = await start(t, {players: 2, cardIds: [CARD, SETUP],
      definitions: {[SETUP]: setupOccupation(SETUP, {clay: 2, food: 30})}});
    let view = await driveUntil(ctx.api, ctx.view, v => ready(v, "lessons"), idle);
    view = await playOccupation(ctx, SETUP);
    view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place"), idle);
    const beforeCard = owner(view).supply.clay;
    view = await playMinor(ctx, CARD);
    assert.ok(owner(view).played_cards.includes(CARD));
    assert.equal(owner(view).supply.clay, beforeCard - 2, "native printed clay payment");

    // Take Meeting Place in R3 so the owner has the first legal R4 action.
    view = await driveUntil(ctx.api, view, v => v.public.round === 3 && ready(v, "meeting_place"), idle, 20);
    assert.equal(view.public.round, 3);
    view = await ctx.api("/api/play", {space: "meeting_place", detail: "None"});
    view = await driveUntil(ctx.api, view, v => v.public.round === 4 && ready(v, "archway") &&
      v.public.workers_placed[0] === 0, idle, 12);
    assert.equal(view.public.round, 4);
    const beforeUse = view;
    await ctx.reload();
    await ctx.openSpace("archway");
    assert.equal(await ctx.page.locator("#nothing").isDisabled(), true, "Archway needs no extra selection");
    const placed = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
    assert.equal(placed.ok, true, placed.text);
    view = placed.view;
    assert.equal(owner(view).supply.food, owner(beforeUse).supply.food + 1, "Archway grants one food immediately");
    assert.equal(view.public.workers_placed[0], 1);
    assert.equal(view.public.space_occupants?.archway, 1);
    assert.equal(view.decision, null, "not until returning home");

    const last = idle(view);
    assert.ok(last, "a final ordinary non-Farmland action");
    view = await ctx.api("/api/play", {space: last[0], detail: last[1]});
    assert.equal(view.public.round, 4);
    assert.equal(view.decision?.type, "d051_archway");
    assert.equal(view.decision.player, 0);
    assert.equal(view.decision.source_card, CARD);
    assert.equal(view.harvest, null, "the move is offered before field/feeding harvest");
    assert.equal(view.public.workers_placed[0], 2);
    const offer = view.decision;
    // CPU may legally occupy Farmland first; choose an independently
    // verified vacant resource action instead of forcing a particular cell.
    const resourceGood = {forest: "wood", clay_pit: "clay", reed_bank: "reed",
      grain_seeds: "grain", fishing: "food", day_laborer: "food"};
    const optionIndex = offer.options.findIndex(o => Object.hasOwn(resourceGood, o.space)
      && o.detail === "None" && (o.space === "grain_seeds" || o.space === "day_laborer"
        || (view.public.accumulations[o.space] ?? 0) > 0));
    assert.ok(optionIndex >= 0, "a genuine vacant resource action can be selected: " + JSON.stringify(offer.options));
    const chosen = offer.options[optionIndex].space;
    const good = resourceGood[chosen];
    const amount = chosen === "grain_seeds" ? 1 : chosen === "day_laborer" ? 2 : view.public.accumulations[chosen];
    assert.ok(amount > 0);
    const beforeResource = owner(view).supply[good] ?? 0;
    assert.equal(view.public.space_occupants?.[chosen] ?? 0, 0);
    const allWorkers = [...view.public.workers_placed];
    assert.ok(offer.options.every(o => (view.public.space_occupants?.[o.space] ?? 0) === 0),
      "only unoccupied action spaces offered");

    // Stale and nonexistent selection IDs are rejected, with actual state
    // unchanged. Pending return-home saving is not assumed to be supported.
    const raw = async (path, data) => {
      const res = await ctx.page.request.post(new URL(path, ctx.page.url()).href, {data});
      return res;
    };
    for (const input of [
      {decision_id: offer.decision_id + 1, d051_archway: optionIndex},
      {decision_id: offer.decision_id, d051_archway: offer.options.length},
    ]) {
      const rejected = await raw("/api/decision", input);
      assert.equal(rejected.ok(), false, "illegal relocation rejected");
      const state = await ctx.page.request.get(new URL("/api/state", ctx.page.url()).href);
      assert.equal(state.ok(), true);
      const unchanged = await state.json();
      assert.deepEqual(unchanged.public, view.public);
      assert.deepEqual(unchanged.decision, offer);
    }

    await ctx.reload();
    const answer = accept ? ctx.page.locator("#actions button").nth(optionIndex)
      : ctx.page.locator("#actions").getByRole("button", {name: "辞退する", exact: true});
    assert.equal(await answer.count(), 1);
    const [response] = await Promise.all([
      ctx.page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
      answer.click(),
    ]);
    const payload = response.request().postDataJSON();
    assert.equal(payload.decision_id, offer.decision_id);
    assert.equal(payload.d051_archway, accept ? optionIndex : null);
    assert.equal(response.ok(), true, await response.text());
    let next = await response.json();
    assert.equal(next.harvest?.phase, "feeding", "ordinary manual harvest remains due");
    assert.deepEqual(next.public.workers_placed, allWorkers, "no extra worker placed");
    assert.equal(owner(next).supply[good] ?? 0, beforeResource + (accept ? amount : 0),
      "only accepted relocation receives the actual board resource");
    assert.equal(next.public.space_occupants?.[chosen] ?? 0, accept ? 1 : 0);
    assert.equal(next.public.space_occupants?.archway ?? 0, accept ? 0 : 1);
    const foodBeforeFeeding = next.harvest.preview.players[0].supply.food;
    assert.ok(foodBeforeFeeding >= 4);
    await openHarvestEditor(ctx.page);
    const fed = await confirmHarvestUi(ctx.page);
    assert.equal(fed.ok, true, fed.text);
    next = await finishHarvest(ctx.api, fed.view);
    assert.equal(next.harvest, null);
    assert.equal(next.public.round, 5);
    assert.equal(owner(next).supply.food, foodBeforeFeeding - 4);
    if (good !== "food" && good !== "grain") assert.equal(owner(next).supply[good] ?? 0,
      beforeResource + (accept ? amount : 0));
    const saved = (await ctx.api("/api/save", {})).save_text;
    await saveReload(ctx, loaded => assert.deepEqual(loaded.public, next.public));
    assert.equal((await ctx.api("/api/save", {})).save_text, saved, "canonical replay and identical re-save");
    assert.deepEqual(ctx.errors, []);
  });
}
