"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {chromium} = require("playwright-core");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const post = (page, path) => page.waitForResponse(r =>
  new URL(r.url()).pathname === path && r.request().method() === "POST");

async function openWork(page, space) {
  const tile = page.locator('#actions button[data-space="' + space + '"]');
  for (let i = 0; i < 8 && !await tile.isVisible(); i++)
    await page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true}).click();
  await tile.click();
}

async function choose(page, field, value) {
  const next = post(page, "/api/play");
  await page.locator(field).selectOption(value);
  await page.locator("#confirm").click();
  const r = await next;
  assert.ok(r.ok(), await r.text());
  await page.locator("#editor").waitFor({state: "hidden"});
  return r.json();
}

async function save(page) {
  const r = await page.request.post(new URL("/api/save", origin).href, {data: {}});
  assert.ok(r.ok(), await r.text());
  return (await r.json()).save_text;
}

test("After-card fencing reuses the farm picker without occupying the Fences space", async t => {
  const executablePath = process.env.AGRICOLA_CHROME_BIN;
  const browser = await chromium.launch({...(executablePath ? {executablePath} : {channel: "chrome"}), headless: true});
  t.after(() => browser.close());
  // All draws are equivalent so the test does not depend on picking a card from the production pool.
  const definitions = Array.from({length: 14}, (_, i) => [
    {id: "FENCE_TEST_OCC_" + i, kind: "occupation", cost: [], points: 0,
      effects: [{OnPlayGain: {good: "wood", amount: 4}}]},
    {id: "FENCE_TEST_MINOR_" + i, kind: "minor_improvement", cost: [], points: 0,
      effects: [{OnPlayOptionalFence: {pricing: "normal"}}]},
  ]).flat();
  for (const build of [true, false]) await t.test(build ? "build" : "decline", async () => {
    const page = await browser.newPage({locale: "ja-JP", viewport: {width: 390, height: 844}});
    const errors = [];
    page.on("pageerror", error => errors.push(String(error)));
    try {
      await page.goto(origin);
      await page.waitForFunction(() => state !== null && !busy);
      const initial = await page.evaluate(async definitions => {
        if (!await request("/api/new", {players: 2, seed: 1, card_set: {definitions}}))
          throw Error(document.querySelector("#notice").textContent);
        return state;
      }, definitions);
      assert.equal(initial.public.active_player, 0);
      const occupation = initial.hand.find(id => id.startsWith("FENCE_TEST_OCC_"));
      const minor = initial.hand.find(id => id.startsWith("FENCE_TEST_MINOR_"));
      await openWork(page, "lessons");
      const before = await choose(page, "#occupation", occupation);
      assert.ok(before.available.includes("meeting_place"));
      assert.equal(before.public.players[0].supply.wood, 4);

      await openWork(page, "meeting_place");
      const paused = await choose(page, "#minor", minor);
      assert.equal(paused.decision?.type, "granted_fence");
      await page.locator("#chooseGrantedFence").click();
      assert.equal(await page.locator("#farmPicker").isVisible(), true);
      assert.equal(await page.locator("#fenceAnimals").isVisible(), true);
      await page.locator("#pastures").fill("2");
      await page.locator("#cancel").click();
      assert.equal(await page.locator("#chooseGrantedFence").isVisible(), true,
        "closing the picker does not answer the decision");
      const answered = post(page, "/api/decision");
      if (build) {
        await page.locator("#chooseGrantedFence").click();
        assert.equal(await page.locator("#pastures").inputValue(), "");
        await page.locator('#farmPicker button[data-cell="2"]').click();
        await page.locator("#pickerAddPasture").click();
        assert.equal(await page.locator("#pastures").inputValue(), "2");
        await page.locator("#confirm").click();
      } else {
        await page.locator("#declineGrantedFence").click();
      }
      const response = await answered;
      assert.ok(response.ok(), await response.text());
      const answer = response.request().postDataJSON();
      assert.equal(answer.decision_id, paused.decision.decision_id);
      assert.deepEqual(answer.plan, build ? {pastures: [[2]]} : null);
      const result = await response.json();
      assert.equal(result.decision, null);
      const owner = result.public.players[0];
      assert.equal(owner.supply.wood, build ? 0 : 4);
      assert.equal(owner.fences.length, build ? 4 : 0);
      assert.ok(owner.played_cards.includes(minor));
      const text = await save(page);
      const ownWork = JSON.parse(text).game.log.events
        .map(event => event.payload.Work)
        .filter(action => action?.player === 0);
      assert.deepEqual(ownWork.map(work => work.action.space), ["lessons", "meeting_place"]);
      const loaded = post(page, "/api/load");
      await page.locator("#loadGame").setInputFiles({
        name: "granted-fencing.json", mimeType: "application/json", buffer: Buffer.from(text),
      });
      const r = await loaded;
      assert.ok(r.ok(), await r.text());
      await page.waitForFunction(() => !busy);
      assert.ok(await save(page) === text, "the committed choice replays exactly");
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });
});
