"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, start, drive, idleAction, woodAction, owner, playMinor,
  loadSaveText, finishHarvestApi,
} = require("./support/verify-batch2.cjs");

// C056 給餌柵 (Feed Fence): every newly built stable grants 1 food, and the
// last (fourth) stable grants 3 instead. One stable in each Build action may
// instead pay 1 clay. This scenario uses the ordinary Web deal, Meeting Place
// minor-improvement form, resource spaces, Farm Expansion form and decision
// API. No supply, hand, played-card, or board state is injected.

const SAFE_IDLE = [
  "day_laborer", "fishing", "grain_seeds", "reed_bank", "resource_market",
  "western_quarry", "eastern_quarry", "traveling_players", "hollow",
];

function quiet(view) {
  const space = SAFE_IDLE.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

function clayAction(view) {
  return view.legal.includes("clay_pit") ? ["clay_pit", "None"] : null;
}

function atFreshHumanTurn(view) {
  return view.public.active_player === 0 && view.public.workers_placed[0] === 0 &&
    !view.decision && !view.harvest;
}

async function saveText(ctx) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  return saved.save_text;
}

async function playC056(ctx, view) {
  assert.ok(view.hand.includes("C056"), "C056 was dealt to the human hand");
  assert.ok(view.legal.includes("meeting_place"));
  assert.ok(owner(view).supply.wood >= 1, "the printed wood cost is affordable");
  const played = await playMinor(ctx, "C056");
  assert.ok(owner(played).played_cards.includes("C056"), "C056 was really played");
  return played;
}

async function makeCheckpoints(ctx) {
  const {api} = ctx;
  let view = await drive(api, ctx.view,
    v => v.legal.includes("meeting_place") && owner(v).supply.wood >= 1 &&
      !v.decision && !v.harvest,
    v => {
      if (owner(v).supply.wood < 1) {
        const action = woodAction(v);
        if (action) return action;
      }
      return quiet(v);
    }, 240);
  assert.ok(view.hand.includes("C056"));
  view = await playC056(ctx, view);
  if (view.harvest) view = await finishHarvestApi(api, view);
  assert.equal(view.decision, null, "playing C056 has no hidden pending choice");

  // First checkpoint: wood is available for an ordinary stable, but there is
  // no clay. It also provides the negative clay-choice case.
  view = await drive(api, view,
    v => atFreshHumanTurn(v) && v.legal.includes("farm_expansion") &&
      owner(v).supply.wood >= 2 && owner(v).supply.clay === 0,
    v => {
      if (owner(v).supply.wood < 2) {
        const action = woodAction(v);
        if (action) return action;
      }
      return quiet(v);
    }, 300);
  assert.equal(owner(view).farm.filter(cell => cell.stable).length, 0);
  const woodOnly = await saveText(ctx);

  // Second checkpoint: both payment methods are affordable for one stable.
  view = await drive(api, view,
    v => atFreshHumanTurn(v) && v.legal.includes("farm_expansion") &&
      owner(v).supply.wood >= 2 && owner(v).supply.clay >= 1,
    v => {
      if (owner(v).supply.clay < 1) {
        const action = clayAction(v);
        if (action) return action;
      }
      return quiet(v);
    }, 300);
  const both = await saveText(ctx);

  // Third checkpoint: enough resources for all four stables in one Build.
  // The driver never builds during setup, so these are the first four stables.
  view = await drive(api, view,
    v => atFreshHumanTurn(v) && v.legal.includes("farm_expansion") &&
      owner(v).supply.wood >= 6 && owner(v).supply.clay >= 1 &&
      (v.detail_hints?.farm_expansion?.stable_cells ?? []).length >= 4,
    v => {
      if (owner(v).supply.wood < 6) {
        const action = woodAction(v);
        if (action) return action;
      }
      if (owner(v).supply.clay < 1) {
        const action = clayAction(v);
        if (action) return action;
      }
      return quiet(v);
    }, 500);
  assert.equal(owner(view).farm.filter(cell => cell.stable).length, 0);
  const fourStables = await saveText(ctx);
  return {woodOnly, both, fourStables};
}

async function openBuild(ctx, checkpoint, count = 1, {preview = false} = {}) {
  const beforeView = await loadSaveText(ctx, checkpoint);
  assert.ok(beforeView.legal.includes("farm_expansion"));
  const before = owner(beforeView);
  const cells = beforeView.detail_hints.farm_expansion.stable_cells.slice(0, count);
  assert.equal(cells.length, count, "the checkpoint has enough empty stable sites");
  await ctx.reload();
  await ctx.openSpace("farm_expansion");
  await ctx.page.locator("#stables").fill(cells.join(","));

  if (preview) {
    const beforePreview = await saveText(ctx);
    const [response] = await Promise.all([
      ctx.page.waitForResponse(r =>
        new URL(r.url()).pathname === "/api/preview" && r.request().method() === "POST"),
      ctx.page.locator("#actionPreview").click(),
    ]);
    assert.equal(response.ok(), true, await response.text());
    assert.deepEqual(await response.json(), {legal: true},
      "the normal construction preview accepts the same Build action");
    assert.equal(await saveText(ctx), beforePreview, "preview does not settle the work");
  }

  const built = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(built.ok, true, built.text);
  assert.equal(built.view.decision?.type, "c056_stable_cost_choice",
    `C056 must pause before payment: ${built.text}`);
  return {before, beforeView, cells, view: built.view};
}

async function answer(ctx, useClay) {
  const selector = useClay ? "#c056UseClay" : "#c056UseWood";
  await ctx.page.locator(selector).waitFor({state: "visible"});
  const answered = await ctx.uiPost("/api/decision", () => ctx.page.locator(selector).click());
  assert.equal(answered.ok, true, answered.text);
  assert.notEqual(answered.view.decision?.type, "c056_stable_cost_choice");
  return answered.view;
}

async function assertRejected(ctx, view, useClay) {
  const before = await saveText(ctx);
  const response = await ctx.page.request.post(new URL("/api/decision", BASE).href, {
    data: {decision_id: view.decision.decision_id, use_clay: useClay},
  });
  assert.equal(response.ok(), false, `unaffordable choice must be rejected: ${await response.text()}`);
  assert.equal(await saveText(ctx), before, "rejected payment leaves the canonical state unchanged");
}

async function assertSaveReplay(ctx, settled) {
  const saved = await saveText(ctx);
  const restored = await loadSaveText(ctx, saved);
  assert.deepEqual(restored.public, settled.public, "reload preserves the settled public state");
  assert.deepEqual(restored.hand, settled.hand, "reload preserves the settled hand");
  assert.equal(await saveText(ctx), saved, "save -> load -> event replay is byte-identical");
}

function assertOneStablePayment(before, after, cell, useClay) {
  assert.equal(after.farm[cell].stable, true, "the selected empty site now has a stable");
  assert.equal(after.supply.food, before.supply.food + 1, "one new stable grants exactly 1 food");
  assert.equal(after.supply.wood, before.supply.wood - (useClay ? 0 : 2));
  assert.equal(after.supply.clay, before.supply.clay - (useClay ? 1 : 0));
}

test("C056: normal Web construction, both payment choices, rejection and canonical replay", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {players: 2, cardIds: ["C056"]});
  const {errors} = ctx;
  const checkpoints = await makeCheckpoints(ctx);

  await t.test("unaffordable clay and wood answers are rejected atomically", async () => {
    const woodOnly = await openBuild(ctx, checkpoints.woodOnly);
    assert.equal(woodOnly.view.decision.can_clay, false);
    assert.equal(woodOnly.view.decision.can_wood, true);
    await assertRejected(ctx, woodOnly.view, true);

    // Four stables need six wood after the one-clay substitution. At this
    // checkpoint wood is only enough for one ordinary stable, so the wood
    // answer is not a legal way to complete the requested Build.
    const both = await openBuild(ctx, checkpoints.both, 4);
    assert.equal(both.view.decision.can_clay, true);
    assert.equal(both.view.decision.can_wood, false);
    await assertRejected(ctx, both.view, false);
  });

  await t.test("another seat cannot answer the owner's pending choice", async () => {
    const opened = await openBuild(ctx, checkpoints.both);
    const before = await saveText(ctx);
    const response = await ctx.page.request.post(new URL("/api/decision", BASE).href, {
      data: {
        decision_id: opened.view.decision.decision_id,
        use_clay: true,
        player: 1,
      },
    });
    assert.equal(response.ok(), false, `other-seat answer must be rejected: ${await response.text()}`);
    assert.equal(await saveText(ctx), before, "other-seat rejection changes nothing");
  });

  await t.test("wood payment builds one stable and replays exactly", async () => {
    const opened = await openBuild(ctx, checkpoints.woodOnly);
    const after = await answer(ctx, false);
    const player = owner(after);
    assertOneStablePayment(opened.before, player, opened.cells[0], false);
    await assertSaveReplay(ctx, after);
  });

  for (const useClay of [true, false]) {
    await t.test(`${useClay ? "clay" : "wood"} answer from the same two-option checkpoint`, async () => {
      const opened = await openBuild(ctx, checkpoints.both, 1, {preview: useClay});
      assert.equal(opened.view.decision.can_clay, true);
      assert.equal(opened.view.decision.can_wood, true);
      assert.equal(await ctx.page.locator("#c056UseClay").isVisible(), true);
      assert.equal(await ctx.page.locator("#c056UseWood").isVisible(), true);
      const after = await answer(ctx, useClay);
      assertOneStablePayment(opened.before, owner(after), opened.cells[0], useClay);
      await assertSaveReplay(ctx, after);
    });
  }

  await t.test("four stables pay one clay once and the fourth grants 3 instead of 1", async () => {
    const opened = await openBuild(ctx, checkpoints.fourStables, 4);
    assert.equal(opened.view.decision.can_clay, true);
    const after = await answer(ctx, true);
    const before = opened.before;
    const player = owner(after);
    assert.equal(player.farm.filter(cell => cell.stable).length, 4);
    for (const cell of opened.cells) assert.equal(player.farm[cell].stable, true);
    assert.equal(player.supply.wood, before.supply.wood - 6,
      "one clay stable plus three wood stables costs six wood");
    assert.equal(player.supply.clay, before.supply.clay - 1,
      "the clay substitution is capped at one stable in this Build");
    assert.equal(player.supply.food, before.supply.food + 6,
      "food is 1 + 1 + 1 + 3, not 1 + 1 + 1 + 1 + 3");
    await assertSaveReplay(ctx, after);
  });

  assert.deepEqual(errors, []);
});
