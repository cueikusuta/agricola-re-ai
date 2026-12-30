"use strict";

const assert = require("node:assert/strict");
const { test } = require("node:test");
const h = require("./card-batch3-helpers.cjs");

test("C146: real browser places distinct pair on play and persists across reload", { timeout: 120000 }, async t => {
  const { page, errors, send } = await h.openPage(t);
  const found = await h.findSeed(
    send,
    3,
    ["C146"],
    view =>
      view.hand.includes("C146") &&
      Array.isArray(view.public.revealed) &&
      view.public.revealed.includes("major_improvement"),
    { maxSeed: 120 }
  );
  let view = await h.startGame(send, 3, found.cardSet, found.seed);

  // Reach a legal 3-player state where seat 0 owns Fireplace2 and plays C146 via Lessons.
  for (let guard = 0; guard < 24 && !view.decision; guard++) {
    const owner = h.player(view);
    const available = view.available || [];
    if (owner.improvements.includes("fireplace2") && available.includes("lessons")) {
      view = await h.play(send, "lessons", { PlayOccupation: { card_id: "C146" } });
      break;
    }
    if (
      !owner.improvements.includes("fireplace2") &&
      owner.supply.clay >= 2 &&
      available.includes("major_improvement") &&
      (view.public.improvement_market || []).includes("fireplace2")
    ) {
      view = await h.play(send, "major_improvement", {
        Buy: { improvement: "fireplace2", instant_bake: 0 },
      });
    } else if (!owner.improvements.includes("fireplace2") && available.includes("clay_pit")) {
      view = await h.play(send, "clay_pit", "None");
    } else {
      const space = ["day_laborer", "fishing", "forest", "reed_bank", "grain_seeds"].find(s =>
        available.includes(s)
      );
      assert.ok(space, "expected a legal fallback action");
      view = await h.play(send, space, "None");
    }
    view = await h.resolveHarvest(send, view);
  }

  assert.ok(view.decision, "playing C146 with Fireplace2 must pause for pair placement");
  assert.equal(view.decision.type, "c146_place_pairs");
  assert.equal(view.decision.source_card, "C146");
  assert.equal(view.decision.count, 1);
  assert.equal(view.decision.candidate_pairs.length, 6);

  const supplyBefore = { ...h.player(view).supply };
  const decisionId = view.decision.decision_id;
  const firstPair = view.decision.candidate_pairs[0];

  await h.syncPage(page);
  await page.waitForFunction(() => state?.decision?.type === "c146_place_pairs");
  const checkboxes = page.locator('#actions input[type="checkbox"]');
  const submit = page.locator("#actions").getByRole("button", { name: "選んだ組を置く", exact: true });
  assert.equal(await checkboxes.count(), 6);
  assert.equal(await submit.isDisabled(), true, "submit starts disabled at 0 selected");

  await checkboxes.nth(0).check();
  assert.equal(await submit.isDisabled(), false, "submit enabled at exact count=1");
  await checkboxes.nth(1).check();
  assert.equal(await submit.isDisabled(), true, "submit disabled when over-selected at 2");
  await checkboxes.nth(1).uncheck();
  assert.equal(await submit.isDisabled(), false, "submit re-enabled at exact count=1");

  const { view: after, payload } = await h.uiDecision(page, () => submit.click());
  assert.deepEqual(payload, { decision_id: decisionId, pairs: [firstPair] });
  assert.equal(after.decision ?? null, null);
  assert.deepEqual(after.public.card_storage?.["0"]?.C146?.pairs, [firstPair]);
  assert.deepEqual(h.player(after).supply, supplyBefore, "placement comes from general supply");

  await h.syncPage(page);
  const reloadedPairs = await page.evaluate(() => state?.public?.card_storage?.["0"]?.C146?.pairs);
  assert.deepEqual(reloadedPairs, [firstPair], "stored pair survives browser reload");
  assert.deepEqual(errors, []);
});
