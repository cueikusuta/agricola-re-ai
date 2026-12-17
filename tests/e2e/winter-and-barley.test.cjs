"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {gunzipSync} = require("node:zlib");
const {test} = require("node:test");
const {chromium} = require("playwright-core");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chromeBin = process.env.AGRICOLA_CHROME_BIN;
// Keep the original serialized saves intact, including 64-bit RNG state.
const fixtures = JSON.parse(gunzipSync(fs.readFileSync(path.join(__dirname, "fixtures", "winter-and-barley.json.gz"))));

async function checked(response) {
  assert.ok(response.ok(), await response.text());
  return response.json();
}
function post(page, endpoint, data) {
  return page.request.post(new URL(endpoint, origin).href, {data});
}
function responseFor(page, endpoint) {
  return page.waitForResponse(response => new URL(response.url()).pathname === endpoint
    && response.request().method() === "POST");
}
async function load(page, save) {
  await page.waitForFunction(() => !busy);
  const sent = responseFor(page, "/api/load");
  await page.locator("#loadGame").setInputFiles({
    name:"winter-and-barley.json", mimeType:"application/json", buffer:Buffer.from(save),
  });
  const state = await checked(await sent);
  await page.waitForFunction(() => !busy);
  return state;
}
async function click(page, element, endpoint) {
  const sent = responseFor(page, endpoint);
  await element.click();
  const state = await checked(await sent);
  await page.waitForFunction(() => !busy);
  return state;
}
async function save(page) {
  return (await checked(await post(page, "/api/save", {}))).save_text;
}


async function openSpace(page, space) {
  const tile = page.locator(`#actions button[data-space="${space}"]`);
  for (let n=0; n<8 && !await tile.isVisible(); n++) {
    await page.locator("#actionNav").getByRole("button",{name:"次へ",exact:true}).click();
  }
  await tile.click();
}

test("Barley Mill payment and Winter Caretaker harvest choices", async t => {
  const browser = await chromium.launch({
    ...(chromeBin ? {executablePath:chromeBin} : {channel:"chrome"}), headless:true,
  });
  t.after(() => browser.close());
  for (const [space,option] of [["meeting_place",0],["major_improvement",1]]) {
    await t.test(`A064: choose how to pay on ${space}`, async t => {
      const page = await browser.newPage({viewport:{width:390,height:844}});
      t.after(() => page.close());
      await page.goto(origin);
      const view = await load(page, fixtures.barley);
      const help = await page.locator("#cardHelpBody").textContent();
      assert.match(help,/木1＋（粘土4または石2）/);
      assert.match(help,/収穫した小麦畑1つにつき食料1/);
      const before = view.public.players[0];
      const initial = await save(page);
      await openSpace(page,space);
      if (space === "major_improvement") await page.locator("#buyKind").selectOption("minor");
      await page.locator("#minor").selectOption("A064");
      const payment = page.locator("#barleyPayment");
      assert.equal(await payment.inputValue(), "");
      assert.deepEqual(await payment.locator("option").allTextContents(), ["支払いを選択","粘土4","石2"]);
      await payment.selectOption(String(1-option));
      await payment.selectOption(String(option));
      assert.equal(await save(page),initial);
      const after = (await click(page,page.locator("#confirm"),"/api/play")).public.players[0];
      assert.equal(after.supply.wood, before.supply.wood-1);
      assert.equal(after.supply.clay, before.supply.clay-(option === 0 ? 4 : 0));
      assert.equal(after.supply.stone, before.supply.stone-(option === 1 ? 2 : 0));
      assert.equal(after.card_points, (before.card_points ?? 0)+1);
      const saved = await save(page);
      await load(page,saved);
      assert.equal(await save(page),saved);
    });
  }
  for (const confirmed of [true,false]) {
    await t.test(`C113: ${confirmed ? "buy" : "decline"} after breeding, reload and resume`, async t => {
      const page = await browser.newPage();
      t.after(() => page.close());
      await page.goto(origin);
      await load(page,fixtures.winter);
      assert.match(await page.locator("#cardHelpBody").textContent(),/収穫終了時に食料2で野菜1を購入できます/);
      await openSpace(page,fixtures.last.space);
      let view = await click(page,page.locator("#confirm"),"/api/play");
      for (const phase of ["feeding","breeding"]) {
        assert.equal(view.harvest.phase,phase);
        assert.equal(view.decision,null);
        await page.getByRole("button",{name:"収穫の詳細を指定",exact:true}).click();
        view = await click(page,page.locator("#confirm"),"/api/harvest");
      }
      assert.equal(view.decision.type,"winter_caretaker");
      assert.equal(view.decision.player,0);
      const id = view.decision.decision_id;
      const before = await save(page);
      assert.equal((await post(page,"/api/decision",{decision_id:id+1,confirmed})).ok(),false);
      assert.equal(await save(page),before);
      assert.deepEqual((await load(page,before)).decision,view.decision);
      const button = confirmed ? "#buyWinterVegetable" : "#declineWinterVegetable";
      const result = await click(page,page.locator(button),"/api/decision");
      assert.equal(result.public.round,5);
      const supply = result.public.players[0].supply;
      assert.equal(supply.vegetable,view.public.players[0].supply.vegetable+Number(confirmed));
      assert.equal(supply.food,view.public.players[0].supply.food-2*Number(confirmed));
      assert.equal((await post(page,"/api/decision",{decision_id:id,confirmed})).ok(),false);
      const saved = await save(page);
      await load(page,saved);
      assert.equal(await save(page),saved);
    });
  }
});
