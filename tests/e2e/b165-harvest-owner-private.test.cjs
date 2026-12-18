"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {gunzipSync} = require("node:zlib");
const {test} = require("node:test");
const {chromium} = require("playwright-core");
const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const fixture = JSON.parse(gunzipSync(fs.readFileSync(path.join(__dirname,"fixtures/b165-harvest-owner-private.json.gz"))));
const onPost = (page,route) => page.waitForResponse(r=>r.url()===new URL(route,origin).href && r.request().method()==="POST");
async function click(page,button,route) {
  const waiting=onPost(page,route);
  await button.click();
  const response=await waiting;
  assert.ok(response.ok(),await response.text());
  await page.waitForFunction(()=>!busy);
  return response.json();
}
test("B165 owner selects a standing field before feeding or declines", async t=>{
  const bin=process.env.AGRICOLA_CHROME_BIN;
  const browser=await chromium.launch({...bin?{executablePath:bin}:{channel:"chrome"},headless:true});
  t.after(()=>browser.close());
  for(const use of [false,true]) await t.test(use?"exchange and re-estimate":"decline and re-estimate",async()=>{
    const page=await browser.newPage({viewport:{width:390,height:844}});
    try{
      await page.goto(origin);
      await page.waitForFunction(()=>state!==null&&!busy);
      const loaded=onPost(page,"/api/load");
      await page.locator("#loadGame").setInputFiles({name:"b165.json",mimeType:"application/json",buffer:Buffer.from(fixture.save_text)});
      assert.ok((await loaded).ok());
      await page.waitForFunction(()=>!busy);
      const space=page.locator(`#actions button[data-space="${fixture.space}"]`);
      for(let i=0;i<8&&!await space.isVisible();i++) await page.locator("#actionNav").getByRole("button",{name:"次へ",exact:true}).click();
      await space.click();
      const offer=await click(page,page.locator("#confirm"),"/api/play");
      assert.equal(offer.decision.type,"game_provider");
      assert.equal(offer.harvest,null);
      let feeding;
      if(use){
        await page.locator("#gameProviderDecision").click();
        await page.locator("#gameProviderField0").check();
        feeding=await click(page,page.locator("#confirm"),"/api/decision");
      }else{
        feeding=await click(page,page.getByRole("button",{name:"獲物調達人を辞退する",exact:true}),"/api/decision");
      }
      assert.equal(feeding.harvest.phase,"feeding");
      assert.equal(feeding.harvest.preview.players[0].pet,use?"boar":null);
      await page.getByRole("button",{name:"収穫の詳細を指定",exact:true}).click();
      const breeding=await click(page,page.locator("#confirm"),"/api/harvest");
      assert.equal(breeding.harvest.phase,"breeding");
      await page.getByRole("button",{name:"収穫の詳細を指定",exact:true}).click();
      const done=await click(page,page.locator("#confirm"),"/api/harvest");
      assert.equal(done.public.round,5);
      const saved=await page.request.post(new URL("/api/save",origin).href,{data:{}});
      assert.ok(saved.ok(),await saved.text());
    }finally{await page.close();}
  });
});
