"use strict";
const {test}=require("node:test");
const assert=require("node:assert/strict");
const {readFileSync}=require("node:fs");
const {join}=require("node:path");
const {gunzipSync}=require("node:zlib");
const {connectBrowser} = require("./support/browser.cjs");
const origin=process.env.AGRICOLA_WEB_URL||"http://127.0.0.1:8787/";
const fixture=JSON.parse(gunzipSync(readFileSync(join(__dirname,"fixtures/card-holding-breeding.json.gz"))));
const onPost=(page,route)=>page.waitForResponse(r=>r.url()===new URL(route,origin).href&&r.request().method()==="POST");

test("a boar on A011 and one in the pet space create a real breeding choice without B165",async t=>{
  const bin=process.env.AGRICOLA_CHROME_BIN;
  const browser=await connectBrowser({...bin?{executablePath:bin}:{channel:"chrome"},headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({viewport:{width:390,height:844}});
  async function submit(button,route){
    const waiting=onPost(page,route);
    await button.click();
    const response=await waiting;
    assert.ok(response.ok(),await response.text());
    await page.waitForFunction(()=>!busy);
    return response.json();
  }
  async function load(saveText){
    const waiting=onPost(page,"/api/load");
    await page.locator("#loadGame").setInputFiles({name:"a011-breeding.json",mimeType:"application/json",buffer:Buffer.from(saveText)});
    const response=await waiting;
    assert.ok(response.ok(),await response.text());
    await page.waitForFunction(()=>!busy);
    return response.json();
  }
  await page.goto(origin);
  await page.waitForFunction(()=>state!==null&&!busy);
  await load(fixture.save_text);
  const space=page.locator(`#actions button[data-space="${fixture.space}"]`);
  for(let i=0;i<8&&!await space.isVisible();i++) await page.locator("#actionNav").getByRole("button",{name:"次へ",exact:true}).click();
  await space.click();
  const confirm=page.locator("#confirm");
  const chooseHarvest=page.getByRole("button",{name:"収穫の詳細を指定",exact:true});
  assert.equal((await submit(confirm,"/api/play")).harvest.phase,"feeding");
  await chooseHarvest.click();
  const breeding=await submit(confirm,"/api/harvest");
  assert.equal(breeding.harvest.phase,"breeding");
  assert.deepEqual(breeding.breeding_hints.eligible.map(x=>x.species),["boar"]);
  await chooseHarvest.click();
  await page.locator("#birth_boar").selectOption("Discard");
  assert.equal((await submit(confirm,"/api/harvest")).public.round,5);
  const saved=await page.request.post(new URL("/api/save",origin).href,{data:{}});
  assert.ok(saved.ok());
  const {save_text}=await saved.json();
  const reload=await load(save_text);
  assert.equal(reload.public.round,5);
  assert.equal(reload.public.players[0].pet,"boar");
  assert.deepEqual(reload.public.players[0].card_animal_holdings.find(h=>h.card_id==="A011").animals,["boar"]);
});
