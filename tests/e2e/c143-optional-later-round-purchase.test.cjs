"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");

const CARD = "C143";
const options = v => (v.free_action_hints?.exchanges ?? [])
  .map((action, index) => ({action, index}))
  .filter(item => item.action.CardAnytime?.card_id === CARD);
const quiet = v => ["clay_pit", "reed_bank", "forest", "grain_seeds"].find(s => v.legal.includes(s));

test("C143: ordinary 3p opening decline permits later purchase, while opening accept consumes the same round quota",
  {timeout: 180000}, async t => {
    const {page, send, errors} = await h.openPage(t);
    const cardSet = await h.cardSetFor(send, 3, [CARD]);
    let seed;
    // Locate a legal ordinary deal with a first-round occupation and
    // second-round Day Laborer, not a resource or turn-count fixture.
    for (let trial = 1; trial <= 60; trial++) {
      let v = await h.startGame(send, 3, cardSet, trial, false);
      if (!v.hand.includes(CARD) || !v.legal.includes("lessons")) continue;
      v = await h.play(send, "lessons", {PlayOccupation:{card_id:CARD}});
      if (v.decision?.source_card !== CARD || v.decision?.type !== "spend_resource") continue;
      v = await send("/api/decision", {decision_id:v.decision.decision_id, option_index:null});
      const space = quiet(v);
      if (v.public.round !== 1 || !space) continue;
      v = await h.play(send, space);
      if (v.public.round !== 2 || v.decision?.type !== "c143_round_purchase") continue;
      v = await send("/api/decision", {decision_id:v.decision.decision_id, c143_buy:false});
      if (v.public.round !== 2 || !v.legal.includes("day_laborer")) continue;
      seed = trial;
      break;
    }
    assert.ok(seed, "a real deal reaches the round-two purchase opportunity");
    for (const accept of [false, true]) {
      let view = await h.startGame(send, 3, cardSet, seed, false);
      await h.syncPage(page);
      view = (await h.uiPlay(page, "lessons", p => p.locator("#occupation").selectOption(CARD))).view;
      assert.equal(view.decision?.type, "spend_resource");
      assert.equal(view.decision.source_card, CARD);
      view = (await h.uiDecision(page, () => page.locator("#spendResourceDecline").click())).view;
      assert.ok(h.player(view).played_cards.includes(CARD));
      assert.equal(options(view).length, 0, "no recurring purchase in play round");
      view = await h.play(send, quiet(view));
      assert.equal(view.public.round, 2);
      assert.equal(view.decision?.type, "c143_round_purchase");
      const openingFood = h.player(view).supply.food;
      const openingStone = h.player(view).supply.stone;
      assert.ok(openingFood >= 2);
      await h.syncPage(page);
      view = (await h.uiDecision(page, () =>
        page.locator(accept ? "#c143Buy" : "#c143Decline").click())).view;
      assert.equal(h.player(view).supply.food, openingFood - (accept ? 2 : 0));
      assert.equal(h.player(view).supply.stone, openingStone + Number(accept));
      assert.ok(view.legal.includes("day_laborer"));
      view = await h.play(send, "day_laborer");
      assert.equal(view.public.round, 2);
      assert.equal(view.public.active_player, 0);
      assert.ok(h.player(view).supply.food >= 2);
      let action;
      if (!accept) {
        const items = options(view);
        assert.equal(items.length, 1, "a declined opening does not consume the purchase");
        const item = items[0];
        action = item.action;
        const before = h.player(view);
        assert.ok(before.supply.food >= 4);
        const quota = view.public.work_quota, workers = view.public.workers_placed;
        await h.syncPage(page);
        await page.locator("#free").click();
        await page.locator("#freeKind").selectOption(`exchange:${item.index}`);
        const waiting = page.waitForResponse(r => new URL(r.url()).pathname === "/api/free"
          && r.request().method() === "POST");
        await page.locator("#confirm").click();
        const paid = await waiting;
        assert.ok(paid.ok(), await paid.text());
        assert.deepEqual(paid.request().postDataJSON().action, action);
        view = await paid.json();
        assert.equal(h.player(view).supply.food, before.supply.food - 2);
        assert.equal(h.player(view).supply.stone, before.supply.stone + 1);
        assert.deepEqual(view.public.workers_placed, workers);
        assert.deepEqual(view.public.work_quota, quota);
        await page.waitForFunction(() => !busy);
      } else {
        action = {CardAnytime:{card_id:CARD,effect_index:2,payload:{quantity:1}}};
      }
      assert.equal(options(view).length, 0, "both purchase paths share the same quota");
      const saved = (await send("/api/save", {})).save_text;
      const refused = await page.request.post(h.endpoint("/api/free"), {data:{action}});
      assert.equal(refused.ok(), false);
      assert.equal((await send("/api/save", {})).save_text, saved);
      const response = await page.request.post(h.endpoint("/api/load"), {
        headers:{"content-type":"application/json"}, data:saved,
      });
      assert.ok(response.ok(), await response.text());
      assert.deepEqual((await response.json()).public, view.public);
      assert.equal((await send("/api/save", {})).save_text, saved);
    }
    assert.deepEqual(errors, []);
  });
