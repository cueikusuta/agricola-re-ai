"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, idle, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

const WOOD_SPACES = ["forest", "copse", "grove", "hollow"];
const stackGoods = view => view.public.card_stacks?.["0:E103"]?.items?.map(item => item.good) ?? [];

// E103 狼 (Wolf): plays 1 clay, 1 wood, 1 grain bottom-to-top on itself; when
// the owner gains a good matching the top item, they may move that item to
// their supply and gain 1 wild boar. Only ordinary work actions are driven
// here; harvest field-phase and simultaneous multi-good chains stay out of scope.
test("E103: Wolf top-good take is presented and answered in the ordinary Web work flow", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E103", "E2E_SETUP_E103"],
    definitions: {
      E2E_SETUP_E103: richOccupation("E2E_SETUP_E103", [], {wood: 30, clay: 20, grain: 10}),
    },
  });
  const {api, page, errors} = ctx;
  // Quiet spaces keep the matching actions (wood, grain, clay) available for
  // the asserted turns instead of spending them on setup drift.
  const quiet = view => {
    const space = ["day_laborer", "fishing", "reed_bank", "meeting_place", "farmland"]
      .find(id => view.legal.includes(id));
    return space ? [space, "None"] : idle(view);
  };
  const ready = (view, space) =>
    view.legal.includes(space) && view.public.active_player === 0 &&
    !view.decision && !view.harvest &&
    view.public.workers_placed[0] < view.public.work_quota[0];
  const woodReady = view => WOOD_SPACES.find(space => ready(view, space));
  const work = async (view, space) => api("/api/play", {space, detail: "None"});
  const waitDecision = async () => {
    await page.waitForFunction(() => state?.decision?.type === "wolf_take_top" && !busy);
  };
  const answer = async (buttonId, payload) => {
    const button = page.locator("#actions").getByRole("button", {name: payload});
    assert.equal(await button.count(), 1, `the browser shows the ${buttonId} button`);
    const resolved = await ctx.uiPost("/api/decision", () => button.click());
    assert.equal(resolved.ok, true, resolved.text);
    assert.equal(resolved.view.decision ?? null, null);
    return resolved.view;
  };

  let view = await driveUntil(api, ctx.view,
    v => ready(v, "lessons") && v.hand.includes("E2E_SETUP_E103"),
    quiet, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E103");

  // Genuine on-play stacks clay, wood, grain from bottom to top.
  view = await driveUntil(api, view,
    v => ready(v, "lessons") && v.hand.includes("E103"),
    quiet, 600);
  view = await playOccupation(ctx, "E103");
  assert.ok(view.public.players[0].played_cards.includes("E103"));
  assert.deepEqual(stackGoods(view), ["clay", "wood", "grain"]);
  await page.reload();
  await page.waitForFunction(() =>
    !busy && state?.public?.card_stacks?.["0:E103"]?.items?.map(i => i.good).join(",") === "clay,wood,grain");
  const pileText = await page.locator(".cardStack").first().textContent();
  assert.ok(pileText.includes("麦 → 木 → 粘土"), `UI shows top-to-bottom pile: ${pileText}`);

  // Non-matching wood gain while grain is on top opens no offer.
  view = await driveUntil(api, view, woodReady, quiet, 600);
  const woodBefore = view.public.players[0].supply.wood;
  view = await work(view, woodReady(view));
  assert.equal(view.decision ?? null, null, "non-matching gain must not open the wolf offer");
  assert.ok(view.public.players[0].supply.wood > woodBefore);
  assert.deepEqual(stackGoods(view), ["clay", "wood", "grain"]);

  // Matching grain gain: accept through the browser button.
  view = await driveUntil(api, view, v => ready(v, "grain_seeds"), quiet, 900);
  const grainBefore = view.public.players[0].supply.grain;
  view = await work(view, "grain_seeds");
  assert.equal(view.decision?.type, "wolf_take_top");
  assert.equal(view.decision.source_card, "E103");
  assert.equal(view.decision.good, "grain");
  const decisionId = view.decision.decision_id;
  await page.reload();
  await waitDecision();
  view = await answer("e103WolfAccept", /麦1を受け取り猪1を得る/);
  assert.equal(view.decision?.decision_id, undefined);
  assert.equal(view.public.players[0].supply.grain, grainBefore + 2, "space grain + moved top grain");
  assert.equal(animalCount(view.public.players[0], "boar"), 1, "one wild boar granted");
  assert.equal(view.public.players[0].pet, "boar", "normal animal accommodation fills the pet slot");
  assert.deepEqual(stackGoods(view), ["clay", "wood"]);
  await saveReload(ctx, loaded => {
    assert.deepEqual(stackGoods(loaded), ["clay", "wood"]);
    assert.equal(animalCount(loaded.public.players[0], "boar"), 1);
  });

  // Wood is now on top: declining the printed optional leaves the pile intact.
  view = await driveUntil(api, view, woodReady, quiet, 900);
  const boarBeforeDecline = animalCount(view.public.players[0], "boar");
  view = await work(view, woodReady(view));
  assert.equal(view.decision?.type, "wolf_take_top");
  assert.equal(view.decision.good, "wood");
  await page.reload();
  await waitDecision();
  view = await answer("e103WolfDecline", /辞退する/);
  assert.equal(animalCount(view.public.players[0], "boar"), boarBeforeDecline);
  assert.deepEqual(stackGoods(view), ["clay", "wood"]);

  // Accept the exposed wood; the next boar follows normal rules (no free
  // capacity left, so it is returned to the general supply).
  view = await driveUntil(api, view, woodReady, quiet, 900);
  view = await work(view, woodReady(view));
  assert.equal(view.decision?.type, "wolf_take_top");
  assert.equal(view.decision.good, "wood");
  await page.reload();
  await waitDecision();
  view = await answer("e103WolfAccept", /木1を受け取り猪1を得る/);
  assert.deepEqual(stackGoods(view), ["clay"]);
  assert.equal(animalCount(view.public.players[0], "boar"), 1);

  // Accept the last clay; the emptied stack entry is pruned.
  view = await driveUntil(api, view, v => ready(v, "clay_pit"), quiet, 900);
  const clayBefore = view.public.players[0].supply.clay;
  view = await work(view, "clay_pit");
  assert.equal(view.decision?.type, "wolf_take_top");
  assert.equal(view.decision.good, "clay");
  await page.reload();
  await waitDecision();
  view = await answer("e103WolfAccept", /粘土1を受け取り猪1を得る/);
  assert.deepEqual(stackGoods(view), []);
  assert.ok(view.public.players[0].supply.clay >= clayBefore + 2);

  // Empty pile: a later matching grain gain opens no offer.
  view = await driveUntil(api, view, v => ready(v, "grain_seeds"), quiet, 900);
  const grainAfterEmpty = view.public.players[0].supply.grain;
  view = await work(view, "grain_seeds");
  assert.equal(view.decision ?? null, null, "empty pile must not trigger");
  assert.equal(view.public.players[0].supply.grain, grainAfterEmpty + 1);
  assert.equal(animalCount(view.public.players[0], "boar"), 1);
  await saveReload(ctx, loaded => {
    assert.deepEqual(stackGoods(loaded), []);
    assert.ok(loaded.public.players[0].played_cards.includes("E103"));
  });
  assert.equal(decisionId > 0, true);
  assert.deepEqual(errors, []);
});
