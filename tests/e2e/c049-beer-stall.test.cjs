"use strict";

// C049 Beer Stall: the normal Web feeding editor must execute the printed
// one-grain / five-food exchange for each empty unfenced stable. Setup goods
// are earned by a normally dealt test occupation, not injected into the game.
// The existing Rust Session suite independently builds the materials through
// ordinary resource actions.
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {finishHarvestApi, playOccupation, start} = require("./support/verify-batch2.cjs");

const CARD = "C049";
const SETUP = "E2E_SETUP_C049";
const setup = {
  id: SETUP, kind: "occupation", cost: [], points: 0, effects: [
    {OnPlayGain: {good: "wood", amount: 8}},
    {OnPlayGain: {good: "grain", amount: 2}},
    {OnPlayGain: {good: "food", amount: 20}},
  ],
};
const IDLE = ["day_laborer", "fishing", "clay_pit", "reed_bank", "forest", "grain_seeds", "traveling_players"];

function emptyStables(player) {
  return player.farm.filter(cell => cell.stable && cell.tile === "Empty" && !cell.stable_animal).length;
}

// Never answer the feeding pause in a generic drive loop: that would skip
// the precise user entry point under test.
async function prepareFeeding(t, stableCount, extraCards = []) {
  const ctx = await start(t, {cardIds: [CARD, SETUP, ...extraCards], definitions: {[SETUP]: setup}});
  let view = ctx.view;
  for (let step = 0; step < 40; step++) {
    if (view.harvest) {
      assert.equal(view.harvest.phase, "feeding", "stop before committing harvest feeding");
      break;
    }
    assert.equal(view.decision, null, "setup uses only normal worker actions");
    const player = view.public.players[0];
    const legal = view.legal;
    if (!player.played_cards.includes(SETUP) && legal.includes("lessons")) {
      view = await playOccupation(ctx, SETUP);
      continue;
    }
    if (player.played_cards.includes(SETUP) && !player.played_cards.includes(CARD) &&
        player.supply.wood >= 1 && legal.includes("meeting_place")) {
      view = await ctx.api("/api/play", {space: "meeting_place", detail: {PlayMinor: {card_id: CARD}}});
      assert.equal(view.public.players[0].supply.wood, player.supply.wood - 1);
      continue;
    }
    const extra = extraCards.find(id => !player.played_cards.includes(id));
    if (player.played_cards.includes(SETUP) && extra &&
        player.supply.wood >= 1 && legal.includes("meeting_place")) {
      view = await ctx.api("/api/play", {space: "meeting_place", detail: {PlayMinor: {card_id: extra}}});
      assert.equal(view.public.players[0].supply.wood, player.supply.wood - 1);
      continue;
    }
    if (stableCount === 2 && player.played_cards.includes(CARD) && emptyStables(player) === 0 &&
        player.supply.wood >= 4 && legal.includes("farm_expansion")) {
      const cells = player.farm.map((cell, index) => ({cell, index}))
        .filter(({cell}) => cell.tile === "Empty" && !cell.stable).map(({index}) => index).slice(0, 2);
      assert.equal(cells.length, 2);
      view = await ctx.api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [], stables: cells}}});
      assert.equal(view.public.players[0].supply.wood, player.supply.wood - 4);
      assert.equal(emptyStables(view.public.players[0]), 2);
      continue;
    }
    const space = IDLE.find(id => legal.includes(id));
    assert.ok(space, "a legal filler action is available");
    view = await ctx.api("/api/play", {space, detail: "None"});
  }
  assert.equal(view.public.round, 4, "first harvest reached");
  assert.equal(view.harvest?.phase, "feeding", "the real feeding form has not auto-completed");
  const owner = view.harvest.preview.players[0];
  assert.ok(owner.played_cards.includes(SETUP));
  assert.ok(owner.played_cards.includes(CARD));
  for (const id of extraCards) assert.ok(owner.played_cards.includes(id), id + " is played");
  assert.equal(emptyStables(owner), stableCount, "actual stable construction, not a fallback");
  assert.ok(owner.supply.grain >= 2, "grain is available for both possible units");
  assert.ok(owner.supply.food >= 4, "stored food is enough to feed without grain/crafting");
  assert.equal(owner.family, 2);
  assert.equal(view.feeding_hints?.c049_buys_max ?? 0, stableCount);
  return {ctx, view, owner};
}

for (const entry of [{stables: 2, units: 2}, {stables: 2, units: 0}, {stables: 0, units: 0}]) {
  test("C049: real feeding UI stables=" + entry.stables + " exchange=" + entry.units, {
    timeout: 240000,
  }, async t => {
    const {ctx, owner} = await prepareFeeding(t, entry.stables);
    const {page, errors, api} = ctx;
    await ctx.reload();
    await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
    const control = page.locator("#c049Buys");
    if (entry.stables === 2) {
      assert.equal(await control.count(), 1, "positive legal exchange control must appear");
      assert.deepEqual(await control.locator("option").evaluateAll(options => options.map(o => o.value)), ["0", "1", "2"]);
      assert.ok((await page.locator("label", {hasText: "ビール屋台"}).count()) > 0);
      await control.selectOption(String(entry.units));
    } else {
      assert.equal(await control.count(), 0, "no empty stable means no offer");
    }
    const [sent, answer] = await Promise.all([
      page.waitForRequest(r => new URL(r.url()).pathname === "/api/harvest" && r.method() === "POST"),
      ctx.uiPost("/api/harvest", () => page.locator("#confirm").click()),
    ]);
    assert.equal(answer.ok, true, answer.text);
    assert.equal(sent.postDataJSON().feeding.c049_buys ?? 0, entry.units);
    assert.equal(answer.view.harvest?.phase, "breeding", "feeding plan is committed at the following breeding phase");
    const finished = await finishHarvestApi(api, answer.view);
    const after = finished.public.players[0].supply;
    assert.equal(finished.harvest ?? null, null);
    assert.equal(finished.public.round, 5);
    assert.equal(after.grain, owner.supply.grain - entry.units);
    assert.equal(after.food, owner.supply.food + 5 * entry.units - 4);
    assert.deepEqual(errors, []);
  });
}

// P2 budget linkage: the engine settles A062's grain exchange before the
// Beer Stall conversion, so selecting grain for A062 must narrow the
// Beer Stall options to the grain that remains, and the settled supplies
// must match exactly the two submitted choices.
test("C049: A062 grain selection caps the Beer Stall options", {
  timeout: 240000,
}, async t => {
  const {ctx, owner} = await prepareFeeding(t, 2, ["A062"]);
  const {page, errors, api} = ctx;
  await ctx.reload();
  await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  const grain = owner.supply.grain;
  const keg = page.locator("#a062Grain");
  const stall = page.locator("#c049Buys");
  assert.equal(await keg.count(), 1, "the A062 exchange is offered");
  assert.equal(await stall.count(), 1, "the Beer Stall exchange is offered");
  const stallOptions = () => stall.locator("option").evaluateAll(
    options => options.map(o => ({value: o.value, disabled: o.disabled})),
  );
  const assertStallBudget = async remaining => {
    for (const option of await stallOptions()) {
      assert.equal(option.disabled, Number(option.value) > remaining,
        `option ${option.value} disabled iff above remaining grain ${remaining}`);
    }
  };
  await keg.selectOption(String(Math.min(3, grain)));
  await assertStallBudget(grain - Math.min(3, grain));
  await keg.selectOption("1");
  await assertStallBudget(grain - 1);
  const units = Math.min(2, grain - 1);
  assert.ok(units >= 1, "one Beer Stall unit remains affordable");
  await stall.selectOption(String(units));
  const [sent, answer] = await Promise.all([
    page.waitForRequest(r => new URL(r.url()).pathname === "/api/harvest" && r.method() === "POST"),
    ctx.uiPost("/api/harvest", () => page.locator("#confirm").click()),
  ]);
  assert.equal(answer.ok, true, answer.text);
  assert.equal(sent.postDataJSON().feeding.a062_grain, 1);
  assert.equal(sent.postDataJSON().feeding.c049_buys, units);
  const finished = await finishHarvestApi(api, answer.view);
  const after = finished.public.players[0].supply;
  assert.equal(finished.harvest ?? null, null);
  assert.equal(finished.public.round, 5);
  assert.equal(after.grain, grain - 1 - units);
  assert.equal(after.food, owner.supply.food + 3 + 5 * units - 4);
  assert.deepEqual(errors, []);
});
