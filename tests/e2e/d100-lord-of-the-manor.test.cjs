"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playOccupation, saveReload, start,
} = require("./support/verify-batch7.cjs");

// Fixed, legal deal of the registered D100 with inert filler cards. All farm
// changes are ordinary actions; no feature, resource, round or score injection.
const capped = ["fields", "pastures", "grain", "vegetables", "sheep", "boar", "cattle", "fenced_stables"];

function assertScore(view) {
  const score = view.standings.scores[0];
  const expected = capped.filter(category => score.categories[category] === 4).length;
  assert.equal(score.categories.card_bonus, expected,
    "D100 awards exactly one bonus per max-four category, ignoring other scores");
  assert.equal(score.total, Object.values(score.categories).reduce((sum, points) => sum + points, 0));
  assert.equal(view.standings.scores[1].categories.card_bonus, 0, "the other seat receives no D100 bonus");
  return score;
}

test("D100: real play earns the max-four category bonus at end scoring and replays", {
  timeout: 240000,
}, async t => {
  const ctx = await start(t, {players: 2, cardIds: ["D100"]});
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view, v => v.legal.includes("lessons"), idle);
  view = await playOccupation(ctx, "D100");
  assert.ok(view.public.players[0].played_cards.includes("D100"));
  assert.equal(assertScore(view).categories.card_bonus, 0, "no maximum has yet been reached");
  let seenThree = false;
  let seenFour = false;

  for (let step = 0; step < 140 && !view.public.finished; step++) {
    if (view.harvest) {
      view = await finishHarvest(api, view);
    } else {
      assert.equal(view.decision, null, "the automatic scoring card needs no special decision");
      assert.equal(view.public.active_player, 0);
      const fields = view.public.players[0].farm.filter(cell =>
        typeof cell.tile === "object" && cell.tile.Field).length;
      const plow = view.legal.includes("farmland") && fields < 5
        ? view.detail_hints?.farmland?.plow_cells?.[0] : undefined;
      if (plow !== undefined) {
        // Actual browser input for the plowing boundary, not a crafted state.
        await ctx.reload();
        await ctx.openSpace("farmland");
        await page.locator("#cell").fill(String(plow));
        const result = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
        assert.equal(result.ok, true, result.text);
        view = result.view;
      } else {
        const preferred = ["vegetable_seeds", "grain_seeds", "day_laborer", "fishing",
          "forest", "clay_pit", "reed_bank"];
        // Keep the crops gained by actual actions; prefer food once per round.
        const supply = view.public.players[0].supply;
        const space = supply.food < 5
          ? ["day_laborer", "fishing", ...preferred].find(id => view.legal.includes(id))
          : preferred.find(id => view.legal.includes(id));
        const action = space ? [space, "None"] : idle(view);
        assert.ok(action, "a legal ordinary work action exists");
        view = await api("/api/play", {space: action[0], detail: action[1]});
      }
    }
    if (!view.harvest) {
      const scored = assertScore(view);
      if (scored.categories.fields === 3) seenThree = true;
      if (scored.categories.fields === 4) seenFour = true;
    }
  }
  assert.equal(view.public.finished, true, "the real R14 game completes");
  assert.equal(seenThree, true, "four ordinary fields score three and do not qualify");
  assert.equal(seenFour, true, "five ordinary fields score four and qualify");
  const final = assertScore(view);
  assert.equal(final.categories.fields, 4);
  assert.ok(final.categories.card_bonus >= 1);
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.finished, true);
    assert.deepEqual(loaded.public, view.public);
    assert.deepEqual(loaded.standings, view.standings);
    assertScore(loaded);
  });
  assert.deepEqual(errors, []);
});
