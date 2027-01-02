"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE,
  dealWithCards,
  finishHarvestApi,
  idleAction,
  openBrowser,
  owner,
  playOccupation,
  reload,
  saveReload,
  woodAction,
  start,
} = require("./support/verify-batch2.cjs");

async function reject(page, route, data) {
  const response = await page.request.post(new URL(route, BASE).href, {data});
  assert.equal(response.ok(), false, `${route} should reject invalid input`);
}

async function postDecision(ctx, action) {
  const result = await ctx.uiPost("/api/decision", action);
  assert.equal(result.ok, true, result.text);
  return result.view;
}

async function driveToRound4D097(api, view) {
  for (let step = 0; step < 80; step++) {
    if (view.decision?.type === "returning_home_decision" && view.decision?.source_card === "D097") {
      return view;
    }
    if (view.decision) {
      throw new Error(`unexpected decision ${view.decision.type} (${view.decision.source_card}) at round ${view.public.round}`);
    }
    if (view.harvest) {
      throw new Error(`expected D097 offer before harvest at round ${view.public.round}`);
    }
    if (view.public.finished) {
      throw new Error("game finished before D097 offer");
    }
    const action = owner(view).supply.wood < 6
      ? (woodAction(view) || idleAction(view))
      : (view.legal.includes("day_laborer") ? ["day_laborer", "None"] : idleAction(view));
    assert.ok(action, `no setup action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  throw new Error("did not reach D097 offer in round 4");
}

const HARVEST_ROUNDS = new Set([4, 7, 9, 11, 13, 14]);

async function gatherWoodThenLessons(api, view, targetWood) {
  for (let step = 0; step < 60; step++) {
    if (view.decision) {
      throw new Error(`unexpected decision ${view.decision.type} at round ${view.public.round}`);
    }
    if (view.harvest) {
      view = await finishHarvestApi(api, view);
      continue;
    }
    if (owner(view).supply.wood >= targetWood && view.legal.includes("lessons") && !HARVEST_ROUNDS.has(view.public.round)) {
      return view;
    }
    const action = owner(view).supply.wood < targetWood
      ? (woodAction(view) || idleAction(view))
      : idleAction(view);
    assert.ok(action, `no setup action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  throw new Error(`could not gather ${targetWood} wood with lessons open`);
}

test("B088: Lessons normal accept/decline and no-wood renovation", {timeout: 120000}, async t => {
  await t.test("accept multi-cell paid fences and persist across save/reload", async t2 => {
    const ctx = await start(t2, {cardIds: ["B088"]});
    const view = await gatherWoodThenLessons(ctx.api, ctx.view, 6);
    const woodBefore = owner(view).supply.wood;
    const reedBefore = owner(view).supply.reed;
    const clayBefore = owner(view).supply.clay;

    const paused = await playOccupation(ctx, "B088", "lessons");
    assert.equal(paused.decision?.type, "c016_fences");
    assert.equal(paused.decision?.source_card, "B088");
    assert.equal(paused.decision?.cancellable, false);
    assert.equal(owner(paused).house, "clay");
    assert.equal(owner(paused).supply.wood, woodBefore);
    assert.equal(owner(paused).supply.reed, reedBefore);
    assert.equal(owner(paused).supply.clay, clayBefore);
    assert.match(await ctx.page.locator("#notice").textContent(), /^成功者：/);
    assert.equal(await ctx.page.locator("#saveGame").isDisabled(), false);

    const id = paused.decision.decision_id;
    await reject(ctx.page, "/api/decision", {decision_id: id + 1, detail: null});
    await reject(ctx.page, "/api/decision", {decision_id: id, detail: "None"});
    await saveReload(ctx, loaded => {
      assert.equal(loaded.decision?.type, "c016_fences");
      assert.equal(loaded.decision?.source_card, "B088");
      assert.equal(loaded.decision?.decision_id, id);
    });

    await ctx.page.locator("#c016FencesDecision").click();
    await ctx.page.locator("#pastures").fill("13,14");
    const done = await postDecision(ctx, () => ctx.page.locator("#confirm").click());
    assert.equal(done.decision, null);
    assert.equal(owner(done).house, "clay");
    assert.equal(owner(done).fences.length, 6);
    assert.equal(owner(done).supply.wood, woodBefore - 6);
    assert.equal(owner(done).supply.reed, reedBefore);
    assert.equal(owner(done).supply.clay, clayBefore);
    await saveReload(ctx, loaded => {
      assert.equal(owner(loaded).house, "clay");
      assert.equal(owner(loaded).fences.length, 6);
      assert.equal(owner(loaded).supply.wood, woodBefore - 6);
    });
    assert.deepEqual(ctx.errors, []);
  });

  await t.test("decline optional fences keeps free renovation and wood", async t2 => {
    const ctx = await start(t2, {cardIds: ["B088"]});
    const view = await gatherWoodThenLessons(ctx.api, ctx.view, 6);
    const woodBefore = owner(view).supply.wood;

    const paused = await playOccupation(ctx, "B088", "lessons");
    assert.equal(paused.decision?.type, "c016_fences");
    assert.equal(paused.decision?.source_card, "B088");
    const done = await postDecision(ctx, () =>
      ctx.page.locator("#actions").getByRole("button", {name: "辞退する", exact: true}).click()
    );
    assert.equal(done.decision, null);
    assert.equal(owner(done).house, "clay");
    assert.equal(owner(done).fences.length, 0);
    assert.equal(owner(done).supply.wood, woodBefore);
    assert.deepEqual(ctx.errors, []);
  });

  await t.test("without enough wood renovates for free with no fence offer", async t2 => {
    const ctx = await start(t2, {cardIds: ["B088"]});
    let view = ctx.view;
    assert.equal(owner(view).supply.wood, 0);
    if (!view.legal.includes("lessons")) {
      view = await gatherWoodThenLessons(ctx.api, view, 0);
    }
    const done = await playOccupation(ctx, "B088", "lessons");
    assert.equal(done.decision, null);
    assert.equal(owner(done).house, "clay");
    assert.equal(owner(done).fences.length, 0);
    assert.deepEqual(ctx.errors, []);
  });
});

test("B088: D097 harvest-start free occupation offers paid fences before manual harvest", {timeout: 120000}, async t => {
  for (const build of [true, false]) {
    await t.test(build ? "accept paid fences" : "decline fences", async t2 => {
      const ctx = await start(t2, {cardIds: ["D097", "B088"]});
      let view = ctx.view;
      for (let step = 0; step < 20 && !view.legal.includes("lessons"); step++) {
        const action = idleAction(view);
        assert.ok(action);
        view = await ctx.api("/api/play", {space: action[0], detail: action[1] ?? "None"});
      }
      view = await playOccupation(ctx, "D097", "lessons");
      view = await driveToRound4D097(ctx.api, view);
      const woodBefore = owner(view).supply.wood;
      const reedBefore = owner(view).supply.reed;
      assert.ok(woodBefore >= 6, `expected >= 6 wood before D097 B088, got ${woodBefore}`);

      await reload(ctx.page);
      view = await ctx.page.evaluate(() => state);
      assert.equal(view.decision.type, "returning_home_decision");
      assert.equal(view.decision.source_card, "D097");
      assert.equal(view.decision.op.op, "night_school_occupation");

      const fenceView = await postDecision(ctx, () =>
        ctx.page.locator("#actions button").filter({hasText: /B088/}).click()
      );
      assert.equal(fenceView.decision?.type, "c016_fences");
      assert.equal(fenceView.decision?.source_card, "B088");
      assert.equal(fenceView.decision?.cancellable, false);
      assert.equal(owner(fenceView).house, "clay");
      assert.equal(owner(fenceView).supply.wood, woodBefore);
      assert.equal(owner(fenceView).supply.reed, reedBefore);
      assert.match(await ctx.page.locator("#notice").textContent(), /^成功者：/);
      assert.equal(await ctx.page.locator("#saveGame").isDisabled(), false);

      const id = fenceView.decision.decision_id;
      await reject(ctx.page, "/api/decision", {decision_id: id + 1, detail: null});
      await reject(ctx.page, "/api/decision", {decision_id: id, detail: "None"});
      await saveReload(ctx, loaded => {
        assert.equal(loaded.decision?.type, "c016_fences");
        assert.equal(loaded.decision?.source_card, "B088");
        assert.equal(loaded.decision?.decision_id, id);
      });

      let afterFence;
      if (build) {
        await ctx.page.locator("#c016FencesDecision").click();
        await ctx.page.locator("#pastures").fill("13,14");
        afterFence = await postDecision(ctx, () => ctx.page.locator("#confirm").click());
      } else {
        afterFence = await postDecision(ctx, () =>
          ctx.page.locator("#actions").getByRole("button", {name: "辞退する", exact: true}).click()
        );
      }
      assert.equal(afterFence.decision, null);
      assert.equal(afterFence.harvest?.phase, "feeding");
      assert.equal(owner(afterFence).house, "clay");
      assert.equal(owner(afterFence).fences.length, build ? 6 : 0);
      assert.equal(owner(afterFence).supply.wood, woodBefore - (build ? 6 : 0));
      assert.equal(afterFence.harvest.preview.players[0].house, "clay");
      assert.equal(afterFence.harvest.preview.players[0].fences.length, build ? 6 : 0);

      const nextRound = await finishHarvestApi(ctx.api, afterFence);
      assert.equal(nextRound.public.round, 5);
      assert.equal(owner(nextRound).house, "clay");
      assert.equal(owner(nextRound).fences.length, build ? 6 : 0);
      assert.deepEqual(ctx.errors, []);
    });
  }
});
