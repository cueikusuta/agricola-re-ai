"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");

const CARD = "E014";
const options = v => (v.free_action_hints?.exchanges ?? [])
  .map((action, index) => ({action, index, choice: action.CardAnytime}))
  .filter(item => item.choice?.card_id === CARD);
const roomCells = v => h.player(v).farm.flatMap((cell, i) => cell.tile === "Room" ? [i] : []);

test("E014: normal 2p deal, opponent grows, owner chooses a paid non-first room without a worker",
  {timeout: 300000}, async t => {
    const {page, send, errors} = await h.openPage(t);
    const cardSet = await h.cardSetFor(send, 2, [CARD]);
    let view;
    let deals = 0;
    // Search regular dealt hands; all resources and both family counts are
    // attained by ordinary work, and the CPU is the normal Greedy policy.
    for (let seed = 1; seed <= 50 && deals < 6; seed++) {
      let v = await h.startGame(send, 2, cardSet, seed, false);
      if (!v.hand.includes(CARD)) continue;
      deals++;
      for (let step = 0; step < 22 && !v.public.finished; step++) {
        if (v.harvest) v = await h.resolveHarvest(send, v);
        assert.equal(v.decision, null);
        assert.equal(v.public.active_player, 0);
        const p = h.player(v), other = h.player(v, 1);
        const played = p.played_cards.includes(CARD);
        if (!played || other.family <= p.family) {
          assert.equal(options(v).length, 0, "not played or family tied");
        }
        if (played && other.family > p.family && p.house === "wood"
            && p.supply.wood >= 5 && p.supply.reed >= 2) {
          // The target was reached independently of the free-action hints.
          view = v;
          break;
        }
        const legal = space => v.legal.includes(space);
        let space;
        let detail = "None";
        if (!played && p.supply.wood > 0 && legal("meeting_place")) {
          space = "meeting_place";
          detail = {PlayMinor: {card_id: CARD}};
        } else if (!played && p.supply.wood === 0 && legal("forest")) {
          space = "forest";
        } else if (played && p.supply.wood < 5 && legal("forest")
            && (other.supply.wood >= 5 || other.family > p.family || v.public.round % 2 === 0)) {
          space = "forest";
        } else if (played && p.supply.reed < 2 && legal("reed_bank")
            && (other.supply.reed >= 2 || other.family > p.family || v.public.round % 2 === 0)) {
          space = "reed_bank";
        } else {
          // Leave expansion and family growth to the CPU.
          space = ["day_laborer", "fishing", "clay_pit", "grain_seeds", "meeting_place"]
            .find(legal);
        }
        if (!space) break;
        v = await h.play(send, space, detail);
      }
      if (view) break;
    }
    assert.ok(view, "a real other-seat family growth and normally collected room payment");
    const choices = options(view);
    assert.ok(choices.length >= 2, "all normal adjacent room sites are selectable");
    const selected = choices.at(-1);
    const chosen = selected.choice.payload.farm_cells[0];
    assert.notEqual(chosen, choices[0].choice.payload.farm_cells[0]);
    const before = h.player(view);
    await h.syncPage(page);
    await page.locator("#free").click();
    const label = page.locator(`#freeKind option[value="exchange:${selected.index}"]`);
    assert.match(await label.textContent(), /E014.*通常費用で部屋を建設/);
    await page.locator("#freeKind").selectOption(`exchange:${selected.index}`);
    const waiting = page.waitForResponse(r => new URL(r.url()).pathname === "/api/free"
      && r.request().method() === "POST");
    await page.locator("#confirm").click();
    const response = await waiting;
    assert.ok(response.ok(), await response.text());
    assert.deepEqual(response.request().postDataJSON().action, selected.action);
    const after = await response.json();
    assert.deepEqual(roomCells(after), roomCells(view).concat(chosen).sort((a,b) => a-b));
    assert.equal(h.player(after).supply.wood, before.supply.wood - 5);
    assert.equal(h.player(after).supply.reed, before.supply.reed - 2);
    assert.deepEqual(after.public.workers_placed, view.public.workers_placed);
    assert.deepEqual(after.public.work_quota, view.public.work_quota);
    assert.equal(after.public.round, view.public.round);
    assert.equal(after.public.active_player, 0);
    await page.waitForFunction(() => !busy);
    const saved = (await send("/api/save", {})).save_text;
    const reloaded = page.waitForResponse(r => new URL(r.url()).pathname === "/api/load"
      && r.request().method() === "POST");
    await page.locator("#loadGame").setInputFiles({
      name: "e014.json", mimeType: "application/json", buffer: Buffer.from(saved),
    });
    const loaded = await reloaded;
    assert.ok(loaded.ok(), await loaded.text());
    assert.deepEqual((await loaded.json()).public, after.public);
    assert.equal((await send("/api/save", {})).save_text, saved);
    assert.deepEqual(errors, []);
  });
