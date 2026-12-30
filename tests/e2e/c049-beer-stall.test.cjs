"use strict";

// C049 ビール屋台 (Beer Stall): the printed feeding exchange through the real
// browser UI.
//
// Round 1 plays the card from the human hand with the rendered Meeting Place
// form, round 2 builds two stables with the rendered Farm Expansion form, and
// the round-4 harvest feeding answer is typed into the rendered harvest form
// (`#c049Buys`). Grain and food come from the ordinary Grain Seeds / Day
// Laborer spaces; nothing is injected into the farm or the supply.
//
// The C049 exchange (1 grain -> 5 food per empty stable outside fences) is paid
// inside the feeding phase, before the meal, so the settled position reads as
// grain -units and food + 5*units - 4.
//
// The exact two-unit arithmetic is pinned deterministically by
// tests/c049_beer_stall_web.rs (a fixed two-player table, no CPU). These cases
// prove the same rule through the shipped UI, so the unit count is taken from
// the position the browser actually reached: the CPU opponent may use Grain
// Seeds first, and the form then offers one unit instead of two.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, finishHarvestApi, playMinor, start} = require("./support/verify-batch2.cjs");

const CARD = "C049";
const FEEDING_PRIORITIES = [
  "stored_food", "joinery", "pottery", "basketry", "vegetables",
  "grain", "sheep", "boar", "cattle",
];

function ownerSupply(view) {
  return view.public.players[0].supply;
}

function unfencedEmptyStables(player) {
  return player.farm.filter(
    cell => cell.stable && cell.tile === "Empty" && !cell.stable_animal,
  ).length;
}

/// Plays the human's ordinary actions until the round-4 harvest feeding phase,
/// using the rendered forms for the card play and the stable build. Ordinary
/// resource spaces go through the same `/api/play` endpoint the board uses.
async function reachFeeding(ctx, {buildStables}) {
  let view = ctx.view;
  let playedCard = false;
  let builtStables = false;
  for (let step = 0; step < 160; step++) {
    if (view.harvest) {
      if (view.harvest.phase === "feeding") return view;
      view = await finishHarvestApi(ctx.api, view);
      continue;
    }
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    assert.ok(!view.public.finished, "the harvest arrives before the game ends");
    const player = view.public.players[0];
    const legal = view.legal;
    const wantsStable = buildStables && !builtStables;
    const woodNeeded = !playedCard ? 1 : (wantsStable ? 2 : 0);

    if (woodNeeded > 0 && player.supply.wood < woodNeeded && legal.includes("forest")) {
      view = await ctx.api("/api/play", {space: "forest", detail: "None"});
      continue;
    }
    if (!playedCard && legal.includes("meeting_place")) {
      const woodBefore = player.supply.wood;
      view = await playMinor(ctx, CARD);
      playedCard = true;
      assert.ok(
        view.public.players[0].played_cards.includes(CARD),
        "the rendered form plays C049 into the owner's played area",
      );
      assert.equal(
        ownerSupply(view).wood,
        woodBefore - 1,
        "the printed 1 wood cost is paid",
      );
      continue;
    }
    if (wantsStable && legal.includes("farm_expansion")) {
      const cells = view.detail_hints?.farm_expansion?.stable_cells ?? [];
      assert.ok(cells.length >= 2, "the Farm Expansion offers two stable cells");
      await ctx.reload();
      await ctx.openSpace("farm_expansion");
      await ctx.page.locator("#rooms").fill("");
      await ctx.page.locator("#stables").fill(cells.slice(0, 2).join(","));
      const built = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
      assert.equal(built.ok, true, built.text);
      view = built.view;
      builtStables = true;
      assert.equal(
        unfencedEmptyStables(view.public.players[0]),
        2,
        "the rendered form builds two empty stables outside fences",
      );
      continue;
    }
    if (player.supply.grain < 2 && legal.includes("grain_seeds")) {
      view = await ctx.api("/api/play", {space: "grain_seeds", detail: "None"});
      continue;
    }
    if (player.supply.food < 4 && legal.includes("day_laborer")) {
      view = await ctx.api("/api/play", {space: "day_laborer", detail: "None"});
      continue;
    }
    const idle = ["grain_seeds", "day_laborer", "fishing", "traveling_players"]
      .find(space => legal.includes(space));
    assert.ok(idle, `no usable space at round ${view.public.round}`);
    view = await ctx.api("/api/play", {space: idle, detail: "None"});
  }
  throw new Error("the round-4 harvest feeding phase was not reached");
}

async function openHarvestForm(ctx) {
  await ctx.page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
}

function optionValues(control) {
  return control.locator("option").evaluateAll(options => options.map(o => o.value));
}

test("C049: the feeding form converts grain into food for the empty stables", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {cardIds: [CARD]});
  const feeding = await reachFeeding(ctx, {buildStables: true});
  await ctx.reload();
  const before = feeding.harvest.preview.players[0].supply;
  const stables = unfencedEmptyStables(feeding.harvest.preview.players[0]);
  const units = Math.min(stables, before.grain);
  assert.equal(stables, 2, "two empty stables outside fences stand on the farm");
  assert.ok(units >= 1, "at least one grain is on hand for the exchange");

  await openHarvestForm(ctx);
  const control = ctx.page.locator("#c049Buys");
  assert.equal(await control.count(), 1, "the feeding form must offer the C049 exchange");
  assert.ok(
    (await ctx.page.locator("label", {hasText: "ビール屋台"}).count()) > 0,
    "the printed card is named in the form",
  );
  assert.deepEqual(
    await optionValues(control),
    Array.from({length: units + 1}, (_, index) => String(index)),
    `the form offers 0..${units} units for the empty stables and grain on hand`,
  );
  await control.selectOption(String(units));
  const answer = await ctx.uiPost("/api/harvest", () => ctx.page.locator("#confirm").click());
  assert.equal(answer.ok, true, answer.text);
  assert.ok(answer.view.harvest, "the harvest continues with breeding");

  const finished = await finishHarvestApi(ctx.api, answer.view);
  const after = ownerSupply(finished);
  assert.equal(finished.harvest ?? null, null, "the harvest finished");
  assert.equal(after.grain, before.grain - units, "1 grain is paid per stable");
  assert.equal(
    after.food,
    before.food + 5 * units - 4,
    "5 food are gained per stable and the four-food meal is still paid",
  );
  assert.equal(finished.public.round, 5, "the round-4 harvest ended");
  assert.deepEqual(ctx.errors, []);
});

test("C049: declining the exchange leaves grain and pays only the meal", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {cardIds: [CARD]});
  const feeding = await reachFeeding(ctx, {buildStables: true});
  await ctx.reload();
  const before = feeding.harvest.preview.players[0].supply;

  await openHarvestForm(ctx);
  const control = ctx.page.locator("#c049Buys");
  assert.equal(await control.count(), 1);
  assert.equal(await control.inputValue(), "0", "the form starts on the printed decline");
  const answer = await ctx.uiPost("/api/harvest", () => ctx.page.locator("#confirm").click());
  assert.equal(answer.ok, true, answer.text);
  const finished = await finishHarvestApi(ctx.api, answer.view);
  const after = ownerSupply(finished);
  assert.equal(after.grain, before.grain, "declining keeps every grain");
  assert.equal(after.food, before.food - 4, "only the meal is paid");
  assert.deepEqual(ctx.errors, []);
});

test("C049: no exchange is offered without an empty stable outside fences", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {cardIds: [CARD]});
  const feeding = await reachFeeding(ctx, {buildStables: false});
  await ctx.reload();
  assert.equal(
    unfencedEmptyStables(feeding.harvest.preview.players[0]),
    0,
    "the table has no empty stable outside fences",
  );
  await openHarvestForm(ctx);
  assert.equal(
    await ctx.page.locator("#c049Buys").count(),
    0,
    "the form must not offer a conversion that cannot settle",
  );
  assert.equal(
    feeding.feeding_hints?.c049_buys_max ?? null,
    null,
    "the server does not advertise a ceiling either",
  );
  const before = feeding.harvest.preview.players[0].supply;
  const answer = await ctx.uiPost("/api/harvest", () => ctx.page.locator("#confirm").click());
  assert.equal(answer.ok, true, answer.text);
  const finished = await finishHarvestApi(ctx.api, answer.view);
  const after = ownerSupply(finished);
  assert.equal(after.grain, before.grain, "no grain is spent");
  assert.equal(after.food, before.food - 4, "only the meal is paid");
  assert.deepEqual(ctx.errors, []);
});

test("C049: the answered harvest finishes through the shared helper", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {cardIds: [CARD]});
  const feeding = await reachFeeding(ctx, {buildStables: true});
  await ctx.reload();
  const units = Math.min(
    unfencedEmptyStables(feeding.harvest.preview.players[0]),
    feeding.harvest.preview.players[0].supply.grain,
  );
  const answered = await ctx.api("/api/harvest", {
    feeding: {
      priorities: FEEDING_PRIORITIES,
      preserve_pairs_first: true,
      extra_crafting: [],
      c049_buys: units,
    },
  });
  const finished = await drive(
    ctx.api,
    answered,
    view => !view.harvest,
    view => (view.legal.includes("fishing") ? ["fishing", "None"] : null),
  );
  assert.equal(finished.public.round, 5);
  assert.equal(finished.harvest ?? null, null);
  assert.deepEqual(ctx.errors, []);
});
