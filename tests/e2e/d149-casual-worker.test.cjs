"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// Pool hold: D149 臨時労働者 is implemented and wired into live dispatch, but
// the shared CardPool keeps every OtherPlayerInterruptCard kind outside the
// live-dispatch allowlist out of the ordinary dealt pool
// (src/registry.rs `has_unwired_gameplay_effect`). Releasing that hold is a
// separate decision, so this browser suite proves the hold is intact and then
// exercises the real card through a controlled deal.
test("D149: 臨時労働者 stays out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const cardIds = view.card_definitions.map(card => card.id);
    assert.ok(!cardIds.includes("D149"),
      "D149 stays held out of the " + players + "-player implemented pool");
  }
});

const {start, finishHarvest, saveReload, loadSaveText} = require("./support/verify-batch7.cjs");
const CARD = "D149";
const OFFER = "d149_casual_worker";
const QUARRIES = ["western_quarry", "eastern_quarry"];
// The controlled deal supplies the real held effect shape, not a new effect or
// an injected decision. Pool membership is asserted separately above.
const definition = {id:CARD, kind:"occupation", cost:[], points:0,
  effects:[{OtherPlayerInterruptCard:{kind:"d149_casual_worker"}}]};
const owner = v => v.public.players[0];
const food = p => p.supply.food ?? 0;
const wood = p => p.supply.wood ?? 0;

test("D149: a rival Quarry use prompts the human browser to take food or a free stable or decline", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {players:4, cardIds:[CARD], definitions:{[CARD]:definition}});
  const cardSet = ctx.deal.card_set;
  // The human never uses a Quarry here: only another seat's use may fire D149.
  // Every listed space is a plain space that accepts the `None` detail, so the
  // sweep never opens an unrelated card decision of its own.
  const orders = ["day_laborer", "fishing", "grain_seeds", "clay_pit", "reed_bank",
    "resource_market", "hollow", "copse", "grove", "forest", "traveling_players",
    "farmland", "sheep_market", "meeting_place"];
  async function reach(seed) {
    let view = await ctx.api("/api/new", {players:4, seed, budget:1, card_set:cardSet});
    if (!view.hand.includes(CARD)) return null;
    for (let step = 0; step < 360; step++) {
      if (view.decision?.type === OFFER) return view;
      if (view.decision) return null;
      if (view.harvest) {
        view = await finishHarvest(ctx.api, view);
        continue;
      }
      if (view.public.finished) return null;
      let space;
      let detail = "None";
      if (!owner(view).played_cards.includes(CARD)) {
        space = ["lessons", "extra_lessons"].find(id => view.legal.includes(id));
        if (space) detail = {PlayOccupation:{card_id:CARD}};
      }
      if (!space) space = orders.find(id => view.legal.includes(id));
      if (!space) return null;
      view = await ctx.api("/api/play", {space, detail});
    }
    return null;
  }
  let view, seedUsed;
  const seeds = [ctx.seed, ...Array.from({length:12}, (_, i) => i + 1).filter(seed => seed !== ctx.seed)];
  for (const seed of seeds) {
    view = await reach(seed);
    if (view) { seedUsed = seed; break; }
  }
  assert.ok(view, "a real rival Quarry use must offer D149: " + seeds.join(","));
  const offer = view.decision;
  t.diagnostic("actual rival Quarry D149 seed=" + seedUsed + " R" + view.public.round
    + " actor=" + offer.actor + " space=" + offer.space);
  assert.equal(offer.player, 0);
  assert.equal(offer.source_card, CARD);
  assert.notEqual(offer.actor, 0, "the card owner is not the acting seat");
  assert.ok(QUARRIES.includes(offer.space), "trigger space is a Quarry: " + offer.space);
  assert.ok(owner(view).played_cards.includes(CARD));
  const foodOption = offer.options.find(option => option.choice === "food");
  assert.ok(foodOption, "the 1-food branch is offered");
  assert.equal(foodOption.food, 1);
  const stableOption = offer.options.find(option => option.choice === "stable");
  const cells = stableOption ? stableOption.cells : [];
  for (const cell of cells) {
    assert.ok(!owner(view).farm[cell].stable, "an offered cell is not already stable");
  }

  const initial = (await ctx.api("/api/save", {})).save_text;
  const foodBefore = food(owner(view));
  const woodBefore = wood(owner(view));
  const branches = [{kind:"decline"}, {kind:"food"}];
  if (cells.length) branches.push({kind:"stable", cell: cells[cells.length - 1]});

  for (const branch of branches) {
    const before = await loadSaveText(ctx, initial);
    assert.deepEqual(before.public, view.public);
    assert.deepEqual(before.decision, offer);
    await ctx.reload();
    assert.equal(await ctx.page.locator("#d149Food").count(), 1);
    assert.equal(await ctx.page.locator("#d149Decline").count(), 1);
    for (const cell of cells) {
      assert.equal(await ctx.page.locator("#d149Stable_" + cell).count(), 1);
    }
    const invalid = await ctx.page.request.post(new URL("/api/decision", ctx.page.url()).href, {
      data: {decision_id: offer.decision_id, choice: "stable", cell: 999},
    });
    assert.equal(invalid.ok(), false, "an unoffered cell must be rejected");
    assert.equal((await ctx.api("/api/save", {})).save_text, initial);

    const payload = branch.kind === "decline"
      ? {decision_id: offer.decision_id, choice: null}
      : branch.kind === "food"
        ? {decision_id: offer.decision_id, choice: "food"}
        : {decision_id: offer.decision_id, choice: "stable", cell: branch.cell};
    const selector = branch.kind === "decline"
      ? "#d149Decline"
      : branch.kind === "food" ? "#d149Food" : "#d149Stable_" + branch.cell;
    const [response] = await Promise.all([
      ctx.page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision"
        && r.request().method() === "POST"),
      ctx.page.locator(selector).click(),
    ]);
    assert.equal(response.ok(), true, await response.text());
    assert.deepEqual(response.request().postDataJSON(), payload);
    await ctx.page.waitForFunction(() => !busy);
    let after = await response.json();
    const projected = after.harvest?.preview?.players?.[0] ?? owner(after);
    assert.equal(food(projected), foodBefore + (branch.kind === "food" ? 1 : 0),
      "only the food branch changes food");
    assert.equal(wood(projected), woodBefore, "the printed stable is free");
    const beforeOwner = owner(before);
    if (branch.kind === "stable") {
      assert.equal(projected.farm[branch.cell].stable, true,
        "the stable lands on the cell the browser named");
    } else {
      assert.deepEqual(projected.farm, beforeOwner.farm,
        "decline and food leave the farm untouched");
    }
    assert.notEqual(after.decision?.type, OFFER, "the offer is not repeated");
    if (after.harvest) after = await finishHarvest(ctx.api, after);
    const saved = (await ctx.api("/api/save", {})).save_text;
    await saveReload(ctx, loaded => assert.deepEqual(loaded.public, after.public));
    assert.equal((await ctx.api("/api/save", {})).save_text, saved);
  }
  assert.deepEqual(ctx.errors, []);
});
