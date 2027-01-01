"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, finishHarvest, idle, playMinor, playOccupation, richOccupation,
  saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];
const FEED = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
  extra_crafting: [],
};

// E084 ドリーの母 (Dolly's Mother): free minor improvement, prerequisite 1
// sheep, 1 printed point. During harvest breeding, 1 sheep is enough to breed,
// and this card can hold 1 sheep.
test("E084: one sheep can breed and the newborn can be placed on the card", {
  timeout: 300000,
  todo: "繁殖フェーズの Web フォーム (#birth_sheep) に E084 カードへ収容する選択肢がなく、カードの1頭収容を使えない",
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E084", "E2E_SETUP_E084", "E2E_SETUP_E084_SHEEP"],
    definitions: {
      E2E_SETUP_E084: richOccupation("E2E_SETUP_E084"),
      E2E_SETUP_E084_SHEEP: {
        id: "E2E_SETUP_E084_SHEEP", kind: "occupation", cost: [], points: 0,
        effects: [{OnPlayGainAnimal: {animal: "sheep", amount: 1}}],
      },
    },
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E084"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E084");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E2E_SETUP_E084_SHEEP"),
    idle, 700);
  view = await playOccupation(ctx, "E2E_SETUP_E084_SHEEP");
  assert.equal(animalCount(owner(view), "sheep"), 1, "one sheep is in the farm");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E084"),
    idle, 700);
  view = await playMinor(ctx, "E084");
  assert.ok(owner(view).played_cards.includes("E084"));
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");
  assert.equal(owner(view).sheep_breeding_requirement, 1, "one sheep is enough to breed");

  for (let step = 0; step < 120 && !view.harvest; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    const action = idle(view);
    assert.ok(action, `a filler action exists at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  let current = view;
  while (current.harvest && current.harvest.phase !== "breeding") {
    current = await api("/api/harvest", {feeding: FEED});
  }
  assert.equal(current.harvest?.phase, "breeding", "the breeding phase is reached");
  const hint = current.breeding_hints?.eligible?.find(entry => entry.species === "sheep");
  assert.ok(hint, "the single sheep is eligible to breed");
  assert.ok(hint.destinations.some(entry => entry.destination?.Card === "E084"),
    "the engine offers the E084 card as a destination");

  await ctx.reload();
  await page.waitForFunction(() => state?.harvest?.phase === "breeding" && !busy);
  await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  const options = await page.locator("#birth_sheep option").allTextContents();
  assert.ok(options.some(text => text.includes("ドリーの母")),
    `the breeding form offers the E084 card destination (options: ${options.join(", ")})`);
  const finished = await finishHarvest(api, current);
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E084"));
  });
  void finished;
  assert.deepEqual(errors, []);
});
