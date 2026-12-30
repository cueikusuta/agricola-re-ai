"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil,
  playMinor,
  playOccupation,
  readSave,
  saveReload,
  setupOccupation,
  start,
} = require("./support/verify-batch7.cjs");

const owner = v => v.public.players[0];
const quietSpaces = [
  "reed_bank", "clay_pit", "hollow", "grain_seeds",
  "western_quarry", "eastern_quarry", "copse", "grove", "forest",
];
const quiet = v => {
  const space = quietSpaces.find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
};

async function assertReplayMatches(ctx, view) {
  const before = await readSave(ctx);
  assert.ok(before.game.log.integrity_hash, "canonical save must carry integrity_hash");
  const loaded = await saveReload(ctx, restored => {
    assert.deepEqual(restored.public, view.public);
  });
  const after = await readSave(ctx);
  assert.equal(after.game.log.integrity_hash, before.game.log.integrity_hash);
  return loaded;
}

test("E024: requires 2 occupations, then builds upper-row major and exchanges for hearth on Meeting Place", {
  timeout: 120000,
}, async t => {
  const occ1 = "E2E_SETUP_E024_A";
  const occ2 = "E2E_SETUP_E024_B";
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E024", occ1, occ2],
    definitions: {
      [occ1]: setupOccupation(occ1, {clay: 3, food: 20}),
      [occ2]: setupOccupation(occ2, {wood: 2, stone: 2}),
    },
  });
  let view = ctx.view;

  // Negative: before 2 occupations are played, E024 is not legal on Meeting Place
  // and no major-improvement selector is exposed on Meeting Place.
  view = await driveUntil(ctx.api, view, v => v.legal.includes("meeting_place"), quiet);
  assert.equal(
    (view.detail_hints?.meeting_place?.minors ?? []).includes("E024"),
    false,
    "E024 must stay unplayable before 2 occupations are played",
  );
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  assert.equal(await ctx.page.locator("#buyKind").count(), 0, "no major selector before E024 is played");
  await ctx.page.locator("#editor").evaluate(el => el.close());

  // Play both prerequisite occupations normally via Lessons.
  view = await driveUntil(ctx.api, view, v => v.legal.includes("lessons"), quiet);
  view = await playOccupation(ctx, occ1, "lessons");
  view = await driveUntil(ctx.api, view, v => v.legal.includes("lessons"), quiet);
  view = await playOccupation(ctx, occ2, "lessons");

  // Play E024 normally on Meeting Place once prerequisite is met.
  view = await driveUntil(ctx.api, view, v => v.legal.includes("meeting_place"), quiet);
  assert.equal(
    (view.detail_hints?.meeting_place?.minors ?? []).includes("E024"),
    true,
    "E024 must be playable after 2 occupations",
  );
  view = await playMinor(ctx, "E024", "meeting_place");
  assert.ok(owner(view).played_cards.includes("E024"));

  // Build an upper-row Fireplace (not restricted to D026 Joinery/Well or D131 lower row)
  // via Meeting Place UI.
  view = await driveUntil(ctx.api, view, v => v.legal.includes("meeting_place"), quiet);
  const fireplace = ["fireplace2", "fireplace3"].find(id => view.public.improvement_market.includes(id));
  assert.ok(fireplace, `expected Fireplace2 or Fireplace3 in market: ${view.public.improvement_market}`);
  const fpCost = fireplace === "fireplace2" ? 2 : 3;
  assert.ok(owner(view).supply.clay >= fpCost);

  await ctx.reload();
  await ctx.openSpace("meeting_place");
  assert.equal(await ctx.page.locator("#d131Major").count(), 0, "E024 must not reuse D131-only controls");
  assert.equal(await ctx.page.locator("#d131Tender").count(), 0);
  await ctx.page.locator("#buyKind").selectOption("major");
  assert.equal(await ctx.page.locator("#minor").isVisible(), false);
  const majorOptions = await ctx.page.locator("#meetingMajor option").evaluateAll(xs => xs.map(x => x.value));
  assert.ok(majorOptions.includes(fireplace), `expected upper-row ${fireplace} in ${majorOptions}`);
  if (view.public.improvement_market.includes("joinery")) {
    assert.ok(majorOptions.includes("joinery"), `expected lower-row joinery in ${majorOptions}`);
  }
  await ctx.page.locator("#meetingMajor").selectOption(fireplace);
  await ctx.page.locator("#meetingMajorMode").selectOption("Pay");
  const clayBefore = owner(view).supply.clay;
  const built = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(built.ok, true, built.text);
  view = built.view;
  assert.ok(owner(view).improvements.includes(fireplace));
  assert.ok(!view.public.improvement_market.includes(fireplace));
  assert.equal(owner(view).supply.clay, clayBefore - fpCost);
  assert.equal(view.public.start_player, 0);
  view = await assertReplayMatches(ctx, view);

  // Verify Fireplace -> Hearth exchange is also selectable on Meeting Place via E024.
  view = await driveUntil(ctx.api, view, v => v.legal.includes("meeting_place"), quiet);
  const hearth = ["hearth4", "hearth5"].find(id => view.public.improvement_market.includes(id));
  assert.ok(hearth, `expected Hearth4 or Hearth5 in market: ${view.public.improvement_market}`);
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await ctx.page.locator("#buyKind").selectOption("major");
  const exchangeOptions = await ctx.page.locator("#meetingMajor option").evaluateAll(xs => xs.map(x => x.value));
  assert.ok(exchangeOptions.includes(hearth), `expected ${hearth} via fireplace exchange in ${exchangeOptions}`);
  await ctx.page.locator("#meetingMajor").selectOption(hearth);
  await ctx.page.locator("#meetingMajorMode").selectOption("exchange_" + fireplace);
  const clayBeforeSwap = owner(view).supply.clay;
  const swapped = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(swapped.ok, true, swapped.text);
  view = swapped.view;
  assert.ok(owner(view).improvements.includes(hearth));
  assert.ok(!owner(view).improvements.includes(fireplace));
  assert.ok(view.public.improvement_market.includes(fireplace));
  assert.equal(owner(view).supply.clay, clayBeforeSwap);
  await assertReplayMatches(ctx, view);
  assert.deepEqual(ctx.errors, []);
});
