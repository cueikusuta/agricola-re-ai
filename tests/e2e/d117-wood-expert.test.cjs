"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const post = (page, url) => page.waitForResponse(r =>
  new URL(r.url()).pathname === url && r.request().method() === "POST");

async function openWork(page, space) {
  const tile = page.locator('#actions button[data-space="'+space+'"]');
  for(let i=0;i<8&&!await tile.isVisible();i++)
    await page.locator("#actionNav").getByRole("button",{name:"次へ",exact:true}).click();
  await tile.click();
}

async function confirm(page) {
  const sent = post(page, "/api/play");
  await page.locator("#confirm").click();
  const response = await sent;
  assert.ok(response.ok(), await response.text());
  await page.locator("#editor").waitFor({state:"hidden"});
  return response;
}

async function save(page) {
  const r = await page.request.post(new URL("/api/save",origin).href,{data:{}});
  assert.ok(r.ok(), await r.text());
  return (await r.json()).save_text;
}

async function load(page, text) {
  const sent = post(page,"/api/load");
  await page.locator("#loadGame").setInputFiles({
    name:"wood-expert-test.json",mimeType:"application/json",buffer:Buffer.from(text),
  });
  const r=await sent;
  assert.ok(r.ok(),await r.text());
  await page.waitForFunction(()=>!busy&&document.querySelector("#saveStatus").textContent.startsWith("読み込みました"));
  return r.json();
}

test("D117: choose zero, one, or two wood replacements through Meeting Place", async t => {
  const executablePath=process.env.AGRICOLA_CHROME_BIN;
  const browser=await connectBrowser({...(executablePath?{executablePath}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:390,height:844}});
  await page.goto(origin);
  await page.waitForFunction(()=>state!==null&&!busy);
  const woodExpert=await page.evaluate(async ()=>{
    if(!await request("/api/new",{preset:"implemented",players:2,seed:1}))throw Error("preset");
    return state.card_definitions.find(c=>c.id==="D117");
  });
  assert.ok(woodExpert,"D117 is still in the standard pool");
  const definitions=[woodExpert];
  for(let i=0;i<14;i++){
    if(i<13)definitions.push({id:"TEST_OCC_"+i,kind:"occupation",cost:[],points:0,effects:[]});
    definitions.push({id:"TEST_MINOR_"+i,kind:"minor_improvement",cost:[["wood",2]],points:0,effects:[]});
  }

  const initial=await page.evaluate(async definitions=>{
    if(!await request("/api/new",{players:2,seed:1,card_set:{definitions}}))throw Error("test game");
    return state;
  },definitions);
  assert.equal(initial.public.start_player,0);
  assert.ok(initial.hand.includes("D117"));
  const minor=initial.hand.find(id=>id.startsWith("TEST_MINOR_"));
  assert.ok(minor);
  await openWork(page,"meeting_place");
  await page.locator("#minor").selectOption(minor);
  assert.equal(await page.locator("#woodExpertTender").count(),0,"not offered before playing D117");
  await page.locator("#cancel").click();
  await openWork(page,"lessons");
  await page.locator("#occupation").selectOption("D117");
  const ready=await (await confirm(page)).json();
  assert.ok(ready.available.includes("meeting_place"));
  assert.ok(ready.public.players[0].played_cards.includes("D117"));
  const baseline=await save(page);
  for(const amount of [0,1,2])await t.test("replace "+amount+" wood",async ()=>{
    await load(page,baseline);
    await openWork(page,"meeting_place");
    const tender=page.locator("#woodExpertTender");
    await page.locator("#minor").selectOption(minor);
    assert.deepEqual(await tender.locator("option").allTextContents(),
      ["代用しない","食料1で木材1を代用","食料1で木材2を代用"]);
    await tender.selectOption(String(amount));
    const preview=post(page,"/api/preview");
    await page.locator("#actionPreview").click();
    const checked=await preview;
    assert.deepEqual(await checked.json(),{legal:true});
    assert.equal(await save(page),baseline,"preview is read-only");
    const committed=await confirm(page);
    assert.deepEqual({kind:"work",...committed.request().postDataJSON()},checked.request().postDataJSON());
    const before=ready.public.players[0].supply;
    const after=(await committed.json()).public.players[0].supply;
    assert.deepEqual([before.wood-after.wood,before.food-after.food],[2-amount,amount?1:0]);
    const text=await save(page);
    await load(page,text);
    assert.equal(await save(page),text,"the committed choice replays exactly");
  });
});
