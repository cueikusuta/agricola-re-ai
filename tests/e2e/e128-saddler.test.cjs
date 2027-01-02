"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, fieldCount, isField, openHand, playMinor, playOccupation,
  richOccupation, saveReload, start,
} = require("./support/verify-batch25.cjs");

const farmNeighbors = cell => {
  const row = Math.floor(cell / 5);
  const col = cell % 5;
  const adj = [];
  if (row > 0) adj.push(cell - 5);
  if (row < 2) adj.push(cell + 5);
  if (col > 0) adj.push(cell - 1);
  if (col < 4) adj.push(cell + 1);
  return adj;
};

// E128 馬具屋 (Saddler): each time the owner builds a major improvement
// (including Fireplace-to-Cooking Hearth upgrades; minor improvements excluded),
// may pay 1 food to plow 1 field under normal adjacency rules.
test("E128: major build and upgrade offer optional 1-food plow, cancel/decline/accept/replay work", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E128", "E2E_SETUP_E128", "E2E_MINOR_E128"],
    definitions: {
      E2E_SETUP_E128: richOccupation("E2E_SETUP_E128"),
      E2E_MINOR_E128: {
        id: "E2E_MINOR_E128",
        kind: "minor_improvement",
        cost: [],
        points: 0,
        effects: [],
      },
    },
  });
  const {api, errors, page} = ctx;
  const owner = v => v.public.players[0];
  const readyMajor = v =>
    v.legal.includes("major_improvement") &&
    v.public.active_player === 0 &&
    !v.decision &&
    !v.harvest &&
    v.public.workers_placed[0] < v.public.work_quota[0];

  let view = await openHand(ctx, "E2E_SETUP_E128", "E128");
  view = await playOccupation(ctx, "E128");
  assert.ok(owner(view).played_cards.includes("E128"));

  // Playing a minor improvement on the Major Improvement space must not trigger E128.
  view = await driveQuiet(api, view, readyMajor);
  const foodBeforeMinor = owner(view).supply.food;
  const fieldsBeforeMinor = fieldCount(owner(view));
  view = await playMinor(ctx, "E2E_MINOR_E128", "major_improvement");
  assert.ok(owner(view).played_cards.includes("E2E_MINOR_E128"));
  assert.equal(view.decision, null, "minor improvement play must not offer E128 plow");
  assert.equal(owner(view).supply.food, foodBeforeMinor);
  assert.equal(fieldCount(owner(view)), fieldsBeforeMinor);

  // Building a Fireplace opens the interactive farmland_plow choice without charging up front.
  view = await driveQuiet(api, view, v =>
    readyMajor(v) && ["fireplace2", "fireplace3"].some(id => v.public.improvement_market.includes(id)));
  const fireplace = ["fireplace2", "fireplace3"].find(id =>
    view.public.improvement_market.includes(id));
  const foodBefore = owner(view).supply.food;
  const fieldsBefore = fieldCount(owner(view));
  await ctx.reload();
  await ctx.openSpace("major_improvement");
  await page.locator("#buyKind").selectOption("major");
  await page.locator("#buy").selectOption(fireplace);
  const firstOffer = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(firstOffer.ok, true, firstOffer.text);
  view = firstOffer.view;
  assert.equal(view.decision?.type, "farmland_plow");
  assert.equal(view.decision.source_card, "E128");
  assert.equal(view.decision.amount, 1);
  assert.deepEqual(view.decision.cost, ["food", 1]);
  assert.equal(owner(view).supply.food, foodBefore, "no food charged before accepting");
  assert.equal(fieldCount(owner(view)), fieldsBefore, "no field plowed before accepting");
  const notice = await page.locator("#notice").textContent();
  assert.ok(notice.includes("馬具屋（E128）"), `unexpected notice: ${notice}`);
  assert.ok(notice.includes("食料1"), `unexpected notice: ${notice}`);

  // Reject wrong decision_id and invalid cell atomically.
  const badIdRes = await page.request.post(new URL("/api/decision", page.url()).href, {
    data: {decision_id: view.decision.decision_id + 1, cell: view.decision.valid_sites[0]},
  });
  assert.equal(badIdRes.ok(), false, "wrong decision_id must be rejected");
  const badCellRes = await page.request.post(new URL("/api/decision", page.url()).href, {
    data: {decision_id: view.decision.decision_id, cell: 99},
  });
  assert.equal(badCellRes.ok(), false, "out-of-range cell must be rejected");

  // Canceling rolls back the Fireplace purchase completely.
  const cancelBtn = page.locator("#actions").getByRole("button", {name: "この手を取り消す", exact: true});
  assert.equal(await cancelBtn.isVisible(), true);
  const cancelled = await ctx.uiPost("/api/decision", () => cancelBtn.click());
  assert.equal(cancelled.ok, true, cancelled.text);
  view = cancelled.view;
  assert.equal(view.decision, null);
  assert.equal(owner(view).improvements.includes(fireplace), false, "cancel rolls back purchase");
  assert.equal(owner(view).supply.food, foodBefore);
  assert.equal(fieldCount(owner(view)), fieldsBefore);
  assert.equal(view.public.active_player, 0);

  // Re-buy, reload while pending, then accept via real UI button.
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: fireplace, instant_bake: 0}},
  });
  assert.equal(view.decision?.type, "farmland_plow");
  assert.equal(view.decision.source_card, "E128");
  await page.reload();
  await page.waitForFunction(() => state?.decision?.type === "farmland_plow" && !busy);
  const site1 = view.decision.valid_sites.find(c => c !== 0) ?? view.decision.valid_sites[0];
  const acceptBtn = page.locator("#actions").getByRole("button", {name: `マス${site1}に畑`, exact: true});
  assert.equal(await acceptBtn.isVisible(), true);
  const accepted = await ctx.uiPost("/api/decision", () => acceptBtn.click());
  assert.equal(accepted.ok, true, accepted.text);
  view = accepted.view;
  assert.equal(owner(view).supply.food, foodBefore - 1, "accepting pays 1 food");
  assert.equal(fieldCount(owner(view)), fieldsBefore + 1, "accepting plows 1 field");
  assert.ok(isField(owner(view).farm[site1]), "chosen cell is plowed");
  assert.ok(owner(view).improvements.includes(fireplace));

  // Upgrading Fireplace -> Cooking Hearth also triggers E128 with normal adjacency; decline pays nothing.
  view = await driveQuiet(api, view, v =>
    readyMajor(v) && ["hearth4", "hearth5"].some(id => v.public.improvement_market.includes(id)));
  const hearth = ["hearth4", "hearth5"].find(id => view.public.improvement_market.includes(id));
  const foodBeforeUpgrade = owner(view).supply.food;
  const fieldsBeforeUpgrade = fieldCount(owner(view));
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {BuyWithMode: {improvement: hearth, instant_baking: [], mode: {Exchange: fireplace}}},
  });
  assert.equal(view.decision?.type, "farmland_plow");
  assert.equal(view.decision.source_card, "E128");
  assert.deepEqual(view.decision.cost, ["food", 1]);
  assert.ok(view.decision.valid_sites.length > 0, "adjacent field sites must be offered");
  const adj = farmNeighbors(site1);
  assert.ok(
    view.decision.valid_sites.every(c => adj.includes(c)),
    `upgrade valid_sites ${view.decision.valid_sites} must be adjacent to ${site1}`,
  );
  await page.reload();
  await page.waitForFunction(() => state?.decision?.type === "farmland_plow" && !busy);
  const declineBtn = page.locator("#actions").getByRole("button", {name: "辞退する", exact: true});
  assert.equal(await declineBtn.isVisible(), true);
  const declined = await ctx.uiPost("/api/decision", () => declineBtn.click());
  assert.equal(declined.ok, true, declined.text);
  view = declined.view;
  assert.equal(owner(view).supply.food, foodBeforeUpgrade, "declining pays no food");
  assert.equal(fieldCount(owner(view)), fieldsBeforeUpgrade, "declining plows no field");
  assert.ok(owner(view).improvements.includes(hearth), "Cooking Hearth is owned");
  assert.equal(owner(view).improvements.includes(fireplace), false, "Fireplace was returned");

  // Save/load replay must preserve exact state.
  await saveReload(ctx, loaded => {
    const p = owner(loaded);
    assert.ok(p.played_cards.includes("E128"));
    assert.ok(p.improvements.includes(hearth));
    assert.equal(p.improvements.includes(fireplace), false);
    assert.equal(p.supply.food, foodBeforeUpgrade);
    assert.equal(fieldCount(p), fieldsBeforeUpgrade);
    assert.ok(isField(p.farm[site1]));
  });
  assert.deepEqual(errors, []);
});
