"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");

const CARD = "C094";
const choices = view => (view.free_action_hints?.exchanges ?? [])
  .map((action, index) => ({action, index, build: action.CardAnytime?.payload?.build_stables}))
  .filter(item => item.action.CardAnytime?.card_id === CARD);
const cells = view => h.player(view).farm.flatMap((cell, index) => cell.stable ? [index] : []);
async function serverView(page) {
  const response = await page.request.get(h.endpoint("/api/state"));
  assert.ok(response.ok(), await response.text());
  return response.json();
}
async function reject(page, action) {
  const before = (await serverView(page)).public;
  const response = await page.request.post(h.endpoint("/api/free"), {data: {action}});
  assert.equal(response.ok(), false, await response.text());
  assert.deepEqual((await serverView(page)).public, before);
}
async function buildUi(page, view, entry) {
  const before = h.player(view), count = entry.build.count;
  await h.syncPage(page);
  await page.locator("#free").click();
  const option = page.locator("#freeKind option").filter({hasText: "C094"});
  assert.ok(await option.count(), "C094 must be in the owner free-action editor");
  const selected = page.locator(`#freeKind option[value="exchange:${entry.index}"]`);
  assert.match(await selected.textContent(), new RegExp("木材" + count + "・食料" + count));
  await page.locator("#freeKind").selectOption(`exchange:${entry.index}`);
  const waiting = page.waitForResponse(r => new URL(r.url()).pathname === "/api/free"
    && r.request().method() === "POST");
  await page.locator("#confirm").click();
  const response = await waiting;
  const body = await response.text();
  assert.ok(response.ok(), body);
  assert.deepEqual(response.request().postDataJSON().action, entry.action);
  const after = JSON.parse(body);
  assert.equal(h.player(after).supply.wood, before.supply.wood - count);
  assert.equal(h.player(after).supply.food, before.supply.food - count);
  assert.deepEqual(cells(after), [...cells(view), ...entry.build.cells].sort((a,b) => a-b));
  assert.deepEqual(after.public.workers_placed, view.public.workers_placed);
  assert.deepEqual(after.public.work_quota, view.public.work_quota);
  assert.equal(after.public.active_player, view.public.active_player);
  assert.equal(after.public.round, view.public.round);
  await page.waitForFunction(() => !busy);
  return after;
}

test("C094: ordinary owner selects non-first and batched stable sites, pays wood and food without workers, and replays",
  {timeout: 180000}, async t => {
    const {page, errors, send} = await h.openPage(t);
    // Controlled deal with the unchanged production definition; no added
    // resources, fake occupation effects, or direct state mutation.
    const cardSet = await h.cardSetFor(send, 2, [CARD]);
    let seed;
    for (let trial = 1; trial <= 60; trial++) {
      let probe = await h.startGame(send, 2, cardSet, trial, true);
      if (!probe.hand.includes(CARD) || !probe.legal.includes("forest")) continue;
      probe = await h.play(send, "forest");
      if (!probe.legal.includes("lessons")) continue;
      probe = await h.play(send, "lessons", {PlayOccupation: {card_id: CARD}});
      if (probe.harvest || probe.decision || probe.public.active_player !== 0) continue;
      if (h.player(probe).supply.food < 1) continue;
      if (h.player(probe).supply.food < 3 && !probe.legal.includes("day_laborer")) continue;
      seed = trial;
      break;
    }
    assert.ok(seed, "a real deal and ordinary Forest/Lessons sequence");
    let view = await h.startGame(send, 2, cardSet, seed, true);
    assert.equal(choices(view).length, 0);
    await h.syncPage(page);
    view = (await h.uiPlay(page, "forest")).view;
    assert.equal(h.player(view).supply.wood, 3);
    assert.equal(choices(view).length, 0, "unplayed card offers nothing");
    assert.ok(view.legal.includes("lessons"));
    view = (await h.uiPlay(page, "lessons", p => p.locator("#occupation").selectOption(CARD))).view;
    assert.ok(h.player(view).played_cards.includes(CARD));
    assert.equal(view.public.active_player, 0);
    const single = choices(view).filter(x => x.build?.count === 1);
    assert.ok(single.length >= 2, "at least two distinct legal sites");
    const entry = single.at(-1);
    const invalid = structuredClone(entry.action);
    invalid.CardAnytime.payload.build_stables = {count: 2, cells: [entry.build.cells[0], entry.build.cells[0]]};
    await reject(page, invalid);
    view = await buildUi(page, view, entry);
    await reject(page, entry.action); // now occupied
    // Reach two food using ordinary work; no artificial supply fixture.
    if (h.player(view).supply.food < 2) {
      assert.ok(view.legal.includes("day_laborer"), "normal food source");
      view = await h.play(send, "day_laborer");
    }
    assert.ok(h.player(view).supply.food >= 2);
    assert.ok(h.player(view).supply.wood >= 2);
    const batches = choices(view).filter(x => x.build?.count === 2);
    assert.ok(batches.length >= 2);
    view = await buildUi(page, view, batches.at(-1));
    assert.equal(choices(view).length, 0, "no wood left, so no paid stable offered");
    assert.equal(cells(view).length, 3);

    const saved = (await send("/api/save", {})).save_text;
    const waiting = page.waitForResponse(r => new URL(r.url()).pathname === "/api/load"
      && r.request().method() === "POST");
    await page.locator("#loadGame").setInputFiles({
      name: "c094.json", mimeType: "application/json", buffer: Buffer.from(saved),
    });
    const loaded = await waiting;
    assert.ok(loaded.ok(), await loaded.text());
    assert.deepEqual((await loaded.json()).public, view.public);
    assert.equal((await send("/api/save", {})).save_text, saved);
    assert.deepEqual(errors, []);
  });
