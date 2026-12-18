"use strict";
const assert=require("node:assert/strict");
const {readFileSync}=require("node:fs");
const {join}=require("node:path");
const {gunzipSync}=require("node:zlib");
const {test}=require("node:test");
const {chromium}=require("playwright-core");

const origin=process.env.AGRICOLA_WEB_URL||"http://127.0.0.1:8787/";
const fixtures=JSON.parse(gunzipSync(readFileSync(join(__dirname,"fixtures/a123-combined-payment-private.json.gz"))));
const onPost=(page,path)=>page.waitForResponse(r=>r.url()===new URL(path,origin).href&&r.request().method()==="POST");

test("A123 and B145 are selectable when neither card pays the cost alone",async t=>{
  const bin=process.env.AGRICOLA_CHROME_BIN;
  const browser=await chromium.launch({...bin?{executablePath:bin}:{channel:"chrome"},headless:true});
  t.after(()=>browser.close());
  for(const fixture of fixtures) await t.test(fixture.space,async()=>{
    const page=await browser.newPage({viewport:{width:390,height:844}});
    try{
      await page.goto(origin);
      await page.waitForFunction(()=>state!==null&&!busy);
      async function load(raw){
        const waiting=onPost(page,"/api/load");
        await page.locator("#loadGame").setInputFiles({name:"a123.json",mimeType:"application/json",buffer:Buffer.from(raw)});
        const response=await waiting;
        assert.ok(response.ok(),await response.text());
        await page.waitForFunction(()=>!busy);
        return response.json();
      }
      const shown=await load(fixture.save_text);
      const before=shown.public.players[0];
      assert.ok(shown.legal.includes(fixture.space));
      const space=page.locator(`#actions button[data-space="${fixture.space}"]`);
      for(let i=0;i<8&&!await space.isVisible();i++) await page.locator("#actionNav").getByRole("button",{name:"次へ",exact:true}).click();
      await space.click();
      const room=fixture.space==="farm_expansion";
      if(room) await page.locator("#rooms").fill("1");
      const tender=page.locator(room?"#roomTender1":"#renovationTender");
      const options=await tender.locator("option").evaluateAll(nodes=>nodes.map(node=>node.value));
      assert.deepEqual(options,["","frame_wood"]);
      await tender.selectOption("frame_wood");
      const playing=onPost(page,"/api/play");
      await page.locator("#confirm").click();
      const response=await playing;
      assert.ok(response.ok(),await response.text());
      await page.waitForFunction(()=>!busy);
      const advanced=await response.json();
      const owner=advanced.public.players[0];
      assert.equal(owner.supply.wood,before.supply.wood-2);
      assert.equal(owner.supply.clay,before.supply.clay-(room?3:0));
      assert.equal(owner.supply.reed,0);
      if(room) assert.equal(owner.farm[1].tile,"Room");
      else assert.equal(owner.house,"clay");
      const saved=await page.request.post(new URL("/api/save",origin).href,{data:{}});
      assert.ok(saved.ok(),await saved.text());
      const {save_text}=await saved.json();
      const restored=await load(save_text);
      assert.deepEqual(restored.public.players[0],owner);
    }finally{await page.close();}
  });
});
