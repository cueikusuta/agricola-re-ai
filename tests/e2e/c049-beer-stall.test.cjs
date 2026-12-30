"use strict";

// C049 ビール屋台 (Beer Stall): the printed feeding exchange through the real
// browser UI.
//
// The table is driven with ordinary placements (Forest wood, the Meeting Place
// card play, the Farm Expansion stable build, Grain Seeds, Day Laborer) until
// the round-4 harvest pauses for the human's feeding answer. Only the answer
// itself is typed into the rendered harvest form (`#c049Buys`), which is the
// part this card needed: the form had no control, so a human owner always
// submitted the default decline.
//
// The C049 exchange (1 grain -> 5 food per empty stable outside fences) is paid
// inside the feeding phase, before the meal, so the settled position reads as
// grain -units and food + 5*units - 4. The exact two-unit arithmetic is pinned
// deterministically by tests/c049_beer_stall_web.rs; the unit count here comes
// from the position the browser actually reached, because the CPU opponent can
// take Grain Seeds or the Farm Expansion first.

const assert = require("node:assert/strict");
const fs = require("node:fs");
const {test} = require("node:test");
const {finishHarvestApi, start} = require("./support/verify-batch2.cjs");

const CARD = "C049";

/// Progress notes for CI triage. The node test reporter prefixes test stdout
/// with `# `, so a `::notice` workflow command never reaches the runner as a
/// command; the job summary file is the channel that survives.
function note(step) {
  console.log(`C049e2e: ${step}`);
  const path = process.env.GITHUB_STEP_SUMMARY;
  if (!path) return;
  try {
    fs.appendFileSync(path, `- C049e2e: ${step}\n`);
  } catch {
    // A read-only summary must never mask the test result.
  }
}

const IDLE = ["grain_seeds", "day_laborer", "fishing", "traveling_players", "forest"];

/// Ordinary placements until the harvest pauses for the human's feeding answer.
/// The shared `drive` helper answers every harvest itself, so the round-4 pause
/// needs its own small loop.
async function driveToFeeding(api, view, choose, maxSteps = 60) {
  for (let step = 0; step < maxSteps; step++) {
    if (view.harvest) {
      if (view.harvest.phase === "feeding") return view;
      view = await finishHarvestApi(api, view);
      continue;
    }
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type} during setup`);
    const action = choose(view);
    assert.ok(action, `no legal setup action at round ${view.public.round}`);
    const [space, detail] = action;
    view = await api("/api/play", {space, detail: detail ?? "None"});
  }
  throw new Error("the feeding pause was not reached within the step budget");
}

function unfencedEmptyStables(player) {
  return player.farm.filter(
    cell => cell.stable && cell.tile === "Empty" && !cell.stable_animal,
  ).length;
}

/// Ordinary placements only: pay the card, build two stables, then stock the
/// grain and food the round-4 meal needs.
function chooser(stableCells) {
  return view => {
    const player = view.public.players[0];
    const legal = view.legal;
    const owned = player.played_cards.includes(CARD);
    const stables = unfencedEmptyStables(player);
    const wood = player.supply.wood;
    if (!owned && wood >= 1 && legal.includes("meeting_place")) {
      return ["meeting_place", {PlayMinor: {card_id: CARD}}];
    }
    if (wood < (owned ? 2 : 1) && legal.includes("forest")) return ["forest", "None"];
    if (stables < 2 && wood >= 2 && legal.includes("farm_expansion")) {
      return ["farm_expansion", {Build: {rooms: [], stables: stableCells.slice(0, 2)}}];
    }
    if (stables < 2 && wood < 2 && legal.includes("forest")) return ["forest", "None"];
    if (player.supply.grain < 2 && legal.includes("grain_seeds")) {
      return ["grain_seeds", "None"];
    }
    if (player.supply.food < 4 && legal.includes("day_laborer")) {
      return ["day_laborer", "None"];
    }
    if (stables < 2 && legal.includes("farm_expansion")) {
      return ["farm_expansion", {Build: {rooms: [], stables: stableCells.slice(0, 2)}}];
    }
    const idle = IDLE.find(space => legal.includes(space));
    return idle ? [idle, "None"] : null;
  };
}

test("C049: the feeding form settles the Beer Stall exchange", {
  timeout: 240000,
}, async t => {
  try {
    await run(t);
  } catch (error) {
    note(`failed: ${String((error && error.message) || error).replace(/\s+/g, " ").slice(0, 600)}`);
    throw error;
  }
});

async function run(t) {
  note("start");
  const ctx = await start(t, {cardIds: [CARD]});
  note(`started: card in hand ${JSON.stringify(ctx.view.public.players[0].hand || [])}`.slice(0, 200));
  const stableCells = ctx.view.public.players[0].farm
    .map((cell, index) => ({cell, index}))
    .filter(({cell}) => cell.tile === "Empty" && !cell.stable)
    .map(({index}) => index);
  assert.ok(stableCells.length >= 2, "the farm offers two empty stable cells");
  const feeding = await driveToFeeding(ctx.api, ctx.view, chooser(stableCells));
  note(`reached harvest: phase ${feeding.harvest && feeding.harvest.phase}`);
  assert.equal(feeding.harvest.phase, "feeding", "the round-4 harvest asks for feeding");
  const owner = feeding.harvest.preview.players[0];
  assert.ok(
    owner.played_cards.includes(CARD),
    "the Meeting Place placement put C049 into the played area",
  );
  const stables = unfencedEmptyStables(owner);
  const units = Math.min(stables, owner.supply.grain);
  assert.equal(
    feeding.feeding_hints?.c049_buys_max ?? 0,
    units,
    "the server quotes the ceiling the engine settles",
  );

  note(`owner: stables ${stables} grain ${owner.supply.grain} food ${owner.supply.food}`);
  await ctx.reload();
  await ctx.page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  note("harvest form opened");
  const control = ctx.page.locator("#c049Buys");
  if (units === 0) {
    // The CPU took every Grain Seeds or the Farm Expansion this game, so there
    // is nothing to convert and the form must not invent an offer.
    assert.equal(await control.count(), 0, "no exchange is offered without a unit");
    const answered = await ctx.uiPost("/api/harvest", () => ctx.page.locator("#confirm").click());
    assert.equal(answered.ok, true, answered.text);
    const settled = await finishHarvestApi(ctx.api, answered.view);
    assert.equal(settled.public.players[0].supply.grain, owner.supply.grain);
    assert.deepEqual(ctx.errors, []);
    return;
  }

  assert.ok(stables >= 1, "the table built an empty stable outside fences");
  assert.equal(await control.count(), 1, "the feeding form must offer the C049 exchange");
  assert.ok(
    (await ctx.page.locator("label", {hasText: "ビール屋台"}).count()) > 0,
    "the printed card is named in the form",
  );
  assert.deepEqual(
    await control.locator("option").evaluateAll(options => options.map(o => o.value)),
    Array.from({length: units + 1}, (_, index) => String(index)),
    `the form offers 0..${units} units`,
  );
  note(`control options ${units + 1}`);
  await control.selectOption(String(units));
  const answer = await ctx.uiPost("/api/harvest", () => ctx.page.locator("#confirm").click());
  assert.equal(answer.ok, true, answer.text);
  assert.ok(answer.view.harvest, "the harvest continues with breeding");

  note("feeding submitted");
  const finished = await finishHarvestApi(ctx.api, answer.view);
  const after = finished.public.players[0].supply;
  assert.equal(finished.harvest ?? null, null, "the harvest finished");
  assert.equal(after.grain, owner.supply.grain - units, "1 grain is paid per stable");
  // The exchange settles first, then the meal; a shortfall is begged, so the
  // meal costs at most the four food the printed rule asks for.
  const foodBeforeMeal = owner.supply.food + 5 * units;
  assert.equal(
    after.food,
    foodBeforeMeal - Math.min(4, foodBeforeMeal),
    "5 food are gained per stable and the four-food meal is still paid",
  );
  assert.equal(finished.public.round, 5, "the round-4 harvest ended");
  assert.deepEqual(ctx.errors, []);
}
