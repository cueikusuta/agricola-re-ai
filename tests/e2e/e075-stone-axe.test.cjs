"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {loadSaveText} = require("./support/verify-batch2.cjs");
const {
  driveUntil, idle, playMinor, playOccupation, readSave, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];
const setupIds = ["E2E_SETUP_E075_A", "E2E_SETUP_E075_B"];

// E075 石斧 (Stone Axe): cost 1 wood + 1 clay, prerequisite 2 occupations,
// 1 printed point. After a wood accumulation space (Forest/Copse/Grove), may
// return 1 stone to the general supply to gain 3 additional wood.
test("E075: using Forest offers 1 stone for 3 wood (accept/decline/save-reload)", {
  timeout: 300000,
}, async t => {
  const definitions = Object.fromEntries(setupIds.map(id => [id, richOccupation(id)]));
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E075", ...setupIds],
    definitions,
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes(setupIds[0]),
    idle, 400);
  for (const id of setupIds) {
    view = await driveUntil(api, view,
      v => v.legal.includes("lessons") && v.public.active_player === 0 &&
        !v.decision && !v.harvest && v.hand.includes(id),
      idle, 700);
    view = await playOccupation(ctx, id);
  }
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E075"),
    idle, 700);
  const before = owner(view).supply;
  view = await playMinor(ctx, "E075");
  assert.ok(owner(view).played_cards.includes("E075"));
  assert.equal(owner(view).supply.wood, before.wood - 1, "pays 1 wood");
  assert.equal(owner(view).supply.clay, before.clay - 1, "pays 1 clay");
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  // Pick a non-final worker in a non-harvest round so save/reload covers the open decision.
  view = await driveUntil(api, view,
    v => v.legal.includes("forest") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && ![4, 7, 9, 11, 13, 14].includes(v.public.round) &&
      !v.decision && !v.harvest,
    idle, 600);
  const preForestSave = (await api("/api/save", {})).save_text;
  assert.equal(typeof preForestSave, "string");
  const woodBefore = owner(view).supply.wood;
  const stoneBefore = owner(view).supply.stone;
  const forestPile = view.public.accumulations.forest ?? 0;
  assert.ok(forestPile > 0, "Forest must hold accumulated wood");

  for (const accept of [true, false]) {
    if (!accept) {
      view = await loadSaveText(ctx, preForestSave);
    }
    view = await api("/api/play", {space: "forest", detail: "None"});
    const offer = view.decision;
    assert.equal(offer?.type, "after_worker_optional",
      "the optional Stone Axe exchange is offered");
    assert.equal(offer.source_card, "E075");
    assert.equal(offer.action, "space_return_or_place_exchange");
    assert.equal(offer.space, "forest");
    assert.equal(offer.cost_good, "stone");
    assert.equal(offer.cost_amount, 1);
    assert.equal(offer.place_on_space, false);
    assert.deepEqual(offer.gain_goods, [["wood", 3]]);
    assert.equal(view.public.accumulations.forest ?? 0, 0, "Forest is emptied before decision");

    await saveReload(ctx, loaded => {
      assert.deepEqual(loaded.decision, offer, "open E075 offer survives save/reload");
    });
    await page.waitForFunction(() => state?.decision?.type === "after_worker_optional" && !busy);
    const notice = await page.locator("#notice").textContent();
    assert.match(notice, /石1/, "notice describes the stone cost");
    assert.match(notice, /木3/, "notice describes the wood gain");

    const selector = accept ? "#afterWorkerOptionalAccept" : "#afterWorkerOptionalDecline";
    const resolved = await ctx.uiPost("/api/decision", () => page.locator(selector).click());
    assert.equal(resolved.ok, true, resolved.text);
    assert.equal(resolved.view.decision, null, "decision closes after answer");
    assert.equal(owner(resolved.view).supply.stone, stoneBefore - Number(accept),
      accept ? "pays 1 stone" : "keeps stone on decline");
    assert.equal(owner(resolved.view).supply.wood, woodBefore + forestPile + (accept ? 3 : 0),
      accept ? "gains forest pile plus 3 wood" : "gains forest pile only on decline");
    assert.equal(resolved.view.public.accumulations.forest ?? 0, 0,
      "stone returns to supply, never onto Forest");
    assert.equal(resolved.view.public.space_extra_goods?.forest?.stone ?? 0, 0,
      "no extra stone marker is left on Forest");

    const saved = await readSave(ctx);
    const snapshot = resolved.view.public;
    await saveReload(ctx, loaded => {
      assert.deepEqual(loaded.public, snapshot);
      assert.ok(loaded.public.players[0].played_cards.includes("E075"));
    });
    const reloadedSave = await readSave(ctx);
    assert.deepEqual(reloadedSave.game.public, saved.game.public);
    assert.equal(reloadedSave.game.log.integrity_hash, saved.game.log.integrity_hash);
  }
  assert.deepEqual(errors, []);
});
