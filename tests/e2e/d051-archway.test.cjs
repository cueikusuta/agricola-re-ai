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
  test("D051: real Archway action and R4 " + (accept ? "same-worker Farmland relocation" : "owner decline") +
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
    const optionIndex = offer.options.findIndex(o => o.space === "farmland" && o.detail?.Plow);
    assert.ok(optionIndex >= 0, "a genuine vacant Farmland can be selected");
    const cell = offer.options[optionIndex].detail.Plow.cell;
    assert.equal(owner(view).farm[cell].tile, "Empty");
    assert.equal(view.public.space_occupants?.farmland ?? 0, 0);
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
    const name = accept ? new RegExp("：マス" + cell + "を耕す$") : "辞退する";
    const answer = ctx.page.locator("#actions").getByRole("button", {name, ...(accept ? {} : {exact: true})});
    assert.equal(await answer.count(), 1);
    const response = await ctx.uiPost("/api/decision", () => answer.click());
    assert.equal(response.ok, true, response.text);
    let next = response.view;
    assert.equal(next.harvest?.phase, "feeding", "ordinary manual harvest remains due");
    assert.deepEqual(next.public.workers_placed, allWorkers, "no extra worker placed");
    assert.equal(!!owner(next).farm[cell].tile.Field, accept, "only accepted relocation actually plows");
    assert.equal(next.public.space_occupants?.farmland ?? 0, accept ? 1 : 0);
    assert.equal(next.public.space_occupants?.archway ?? 0, accept ? 0 : 1);
    const foodBeforeFeeding = next.harvest.preview.players[0].supply.food;
    assert.ok(foodBeforeFeeding >= 4);
    await openHarvestEditor(ctx.page);
    const fed = await confirmHarvestUi(ctx.page);
    assert.equal(fed.ok, true, fed.text);
    next = await finishHarvest(ctx.api, fed.view);
    assert.equal(next.harvest, null);
    assert.equal(next.public.round, 5);
    assert.equal(!!owner(next).farm[cell].tile.Field, accept);
    assert.equal(owner(next).supply.food, foodBeforeFeeding - 4);
    const saved = (await ctx.api("/api/save", {})).save_text;
    await saveReload(ctx, loaded => assert.deepEqual(loaded.public, next.public));
    assert.equal((await ctx.api("/api/save", {})).save_text, saved, "canonical replay and identical re-save");
    assert.deepEqual(ctx.errors, []);
  });
}
