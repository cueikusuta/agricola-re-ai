
"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {test} = require("node:test");
const {gunzipSync} = require("node:zlib");
const {chromium} = require("playwright-core");

const baseUrl = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chromeBin = process.env.AGRICOLA_CHROME_BIN;
const CARD = "A139";
// Old v5 saves made by legal 3-player rounds: R1 no clay, R2 with both
// fireplaces affordable, and R4 where the human places the last worker.
const fixtures = JSON.parse(gunzipSync(fs.readFileSync(
  path.join(__dirname, "fixtures", "a139-web-saves.json.gz"),
)));

function posted(page, endpoint) {
  return page.waitForResponse(r =>
    new URL(r.url()).pathname === endpoint && r.request().method() === "POST");
}

async function confirm(page, endpoint) {
  const sent = posted(page, endpoint);
  await page.locator("#confirm").click();
  const response = await sent;
  assert.equal(response.ok(), true, await response.text());
  await page.locator("#editor").waitFor({state: "hidden"});
  return response.json();
}

async function load(page, save) {
  await page.waitForFunction(() => state !== null && !busy);
  const sent = posted(page, "/api/load");
  await page.locator("#loadGame").setInputFiles({
    name: "hollow-warden-test-save.json",
    mimeType: "application/json",
    buffer: Buffer.from(save),
  });
  const response = await sent;
  assert.equal(response.ok(), true, await response.text());
  await page.waitForFunction(() =>
    document.querySelector("#saveStatus").textContent.startsWith("読み込みました"));
  return response.json();
}

async function view(page) {
  const response = await page.request.get(new URL("/api/state", baseUrl).href);
  assert.equal(response.ok(), true);
  return response.json();
}

function post(page, pathname, data) {
  return page.request.post(new URL(pathname, baseUrl).href, {data});
}

async function save(page) {
  const response = await post(page, "/api/save", {});
  assert.equal(response.ok(), true, await response.text());
  return (await response.json()).save_text;
}

function committed(v) {
  return {board: v.public, hand: v.hand, history: v.last_actions};
}

async function openWork(page, space) {
  const tile = page.locator('#actions button[data-space="' + space + '"]');
  for (let i = 0; i < 8 && !await tile.isVisible(); ++i) {
    const next = page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true});
    assert.equal(await next.isEnabled(), true, space + " is available");
    await next.click();
  }
  await tile.click();
}

async function preview(page, before) {
  const sent = posted(page, "/api/preview");
  await page.locator("#actionPreview").click();
  assert.deepEqual(await (await sent).json(), {legal: true});
  assert.deepEqual(await view(page), before);
}


async function begin(page, old) {
  await openWork(page, "lessons");
  await page.locator("#occupation").selectOption(CARD);
  await preview(page, old);
  return confirm(page, "/api/play");
}
async function choose(page, id, price) {
  await page.locator("#fireplaceDecision").click();
  assert.match(await page.locator('#fireplaceChoice option[value="'+id+'"]').textContent(), new RegExp("粘土"+price));
  await page.locator("#fireplaceChoice").selectOption(id);
  return confirm(page, "/api/decision");
}

test("A139: explicit payment, cancellation, and harvest use the same offer", async t => {
  const browser = await chromium.launch({
    ...(chromeBin ? {executablePath:chromeBin} : {channel:"chrome"}),
    headless:true,args:["--no-sandbox"],
  });
  try {
    for (const [key, price] of [["both",2],["both",3],["final",3],["sold",3],["unaffordable",0]]) {
      await t.test(key+" / "+price, async () => {
        const page = await browser.newPage({locale:"ja-JP"});
        try {
          await page.goto(baseUrl);
          const before = await load(page, fixtures[key]);
          const beforeSave = await save(page);
          let stage = await begin(page,before);
          if (!price) {
            assert.equal(stage.decision,null);
            assert.ok(stage.public.players[0].played_cards.includes(CARD));
            assert.deepEqual(stage.public.players[0].improvements,[]);
            return;
          }
          assert.deepEqual(committed(stage),committed(before));
          assert.equal(stage.decision.type,"hollow_warden_fireplace");
          assert.equal(stage.decision.player,0);
          assert.equal(stage.harvest,null);
          assert.deepEqual(stage.decision.options,[
            ...(key==="sold"?[]:[{improvement_id:"Fireplace2",cost:{clay:2}}]),
            {improvement_id:"Fireplace3",cost:{clay:3}},
          ]);
          if (key==="sold") {
            assert.ok(before.public.players[1].improvements.includes("fireplace2"));
            assert.equal((await post(page,"/api/decision",{decision_id:stage.decision.decision_id,improvement_id:"Fireplace2"})).ok(),false);
            assert.deepEqual(await view(page),stage);
          }
          const obsolete=stage.decision.decision_id;
          assert.ok(await page.locator("#saveGame").isDisabled());
          assert.equal((await post(page,"/api/save",{})).ok(),false);
          for (const invalid of [{improvement_id:"Well"},{improvement_id:["Fireplace2","Fireplace3"]},{improvement_id:"Fireplace2",cancel:true}]) {
            assert.equal((await post(page,"/api/decision",{decision_id:obsolete,...invalid})).ok(),false);
            assert.deepEqual(await view(page),stage);
          }
          const cancelled=posted(page,"/api/decision");
          await page.locator("#cancelFireplace").click();
          assert.ok((await cancelled).ok());
          assert.equal(await save(page),beforeSave);
          stage=await begin(page,before);
          assert.notEqual(stage.decision.decision_id,obsolete);
          assert.equal((await post(page,"/api/decision",{decision_id:obsolete,improvement_id:"Fireplace2"})).ok(),false);
          const assertPurchase = player => {
            assert.deepEqual(player.improvements,["fireplace"+price]);
            assert.equal(player.supply.clay,before.public.players[0].supply.clay-price);
            assert.ok(player.played_cards.includes(CARD));
          };
          let done=await choose(page,"Fireplace"+price,price);
          if (key==="final") {
            assert.equal(done.harvest.phase,"feeding");
            assert.deepEqual(committed(done),committed(before));
            assertPurchase(done.harvest.preview.players[0]);
            for (const phase of ["feeding","breeding"]) {
              assert.equal(done.harvest.phase,phase);
              await page.getByRole("button",{name:"収穫の詳細を指定",exact:true}).click();
              done=await confirm(page,"/api/harvest");
            }
            assert.equal(done.public.round,5);
          }
          assert.equal(done.harvest,null);
          assert.equal(done.decision,null);
          assertPurchase(done.public.players[0]);
          const finalSave=await save(page);
          assert.equal((await post(page,"/api/decision",{decision_id:stage.decision.decision_id,improvement_id:"Fireplace2"})).ok(),false);
          assert.equal(await save(page),finalSave);
          assert.deepEqual(committed(await load(page,finalSave)),committed(done));
        } finally { await page.close(); }
      });
    }
    await t.test("simultaneous confirmation buys exactly one offered fireplace", async () => {
      const page=await browser.newPage();
      try {
        await page.goto(baseUrl);
        const before=await load(page,fixtures.both);
        const stage=await begin(page,before);
        const id=stage.decision.decision_id;
        const paths=["Fireplace2","Fireplace3"];
        const replies=await Promise.all(paths.map(improvement_id=>post(page,"/api/decision",{decision_id:id,improvement_id})));
        assert.equal(replies.filter(r=>r.ok()).length,1);
        const index=replies.findIndex(r=>r.ok());
        const done=await view(page);
        assert.deepEqual(done.public.players[0].improvements,[paths[index].toLowerCase()]);
        assert.equal(done.public.players[0].supply.clay,before.public.players[0].supply.clay-(2+index));
        const final=await save(page);
        assert.deepEqual(committed(await load(page,final)),committed(done));
      } finally { await page.close(); }
    });
  } finally { await browser.close(); }
});
