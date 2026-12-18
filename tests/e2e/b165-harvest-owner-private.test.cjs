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

test("B165 assigns two boars separately at R7 and reloads the completed harvest", async t=>{
  const mixedFixtures=JSON.parse(gunzipSync(fs.readFileSync(path.join(__dirname,"fixtures/b165-mixed-housing-private.json.gz"))));
  const bin=process.env.AGRICOLA_CHROME_BIN;
  const browser=await chromium.launch({...bin?{executablePath:bin}:{channel:"chrome"},headless:true});
  t.after(()=>browser.close());
  for(const item of mixedFixtures) await t.test(item.mud_patch?"A011 only opens after spending the final grain":"unfenced stable and fireplace",async()=>{
    const page=await browser.newPage({viewport:{width:390,height:844}});
    try{
      await page.goto(origin);
      await page.waitForFunction(()=>state!==null&&!busy);
      async function load(saveText){
        const waiting=onPost(page,"/api/load");
        await page.locator("#loadGame").setInputFiles({name:"b165-mixed.json",mimeType:"application/json",buffer:Buffer.from(saveText)});
        const response=await waiting;
        assert.ok(response.ok(),await response.text());
        await page.waitForFunction(()=>!busy);
        return response.json();
      }
      await load(item.save_text);
      const space=page.locator(`#actions button[data-space="${item.space}"]`);
      for(let i=0;i<8&&!await space.isVisible();i++) await page.locator("#actionNav").getByRole("button",{name:"次へ",exact:true}).click();
      await space.click();
      const offer=await click(page,page.locator("#confirm"),"/api/play");
      assert.equal(offer.decision.type,"game_provider");
      assert.equal(offer.decision.fields.length,3);
      await page.locator("#gameProviderDecision").click();
      await page.locator("#gameProviderMode").selectOption("manual");
      if(item.mud_patch){
        const card=page.locator("#gameProviderCard0");
        assert.equal(await card.isDisabled(),true);
        await page.locator("#gameProviderField0").check();
        assert.equal(await card.isEnabled(),true);
        assert.equal(await card.getAttribute("max"),"1");
        await card.fill("1");
        await page.locator("#gameProviderField0").uncheck();
        assert.equal(await card.inputValue(),"0");
        assert.equal(await card.isDisabled(),true);
        await page.locator("#gameProviderField0").check();
        await card.fill("1");
      }else{
        await page.locator("#gameProviderField0").check();
        await page.locator("#gameProviderStable0").check();
      }
      await page.locator("#gameProviderField1").check();
      await page.locator("#gameProviderField2").check();
      await page.locator("#gameProviderCook").fill("1");
      const rejected=await page.request.post(new URL("/api/decision",origin).href,{data:{
        decision_id:offer.decision.decision_id,game_provider:offer.decision.fields,
        boars:{animal:"boar",to_pastures:[],to_stables:[],to_cards:item.mud_patch?[{card_id:"A011",quantity:2}]:[],
           pet:false,cook:0,discard:item.mud_patch?0:3}
      }});
      assert.equal(rejected.ok(),false);
      const feeding=await click(page,page.locator("#confirm"),"/api/decision");
      assert.equal(feeding.harvest.phase,"feeding");
      const player=feeding.harvest.preview.players[0];
      if(item.mud_patch) assert.deepEqual(player.card_animal_holdings.find(c=>c.card_id==="A011").animals,["boar"]);
      else assert.equal(player.farm[10].stable_animal,"boar");
      await page.getByRole("button",{name:"収穫の詳細を指定",exact:true}).click();
      const breeding=await click(page,page.locator("#confirm"),"/api/harvest");
      assert.equal(breeding.harvest.phase,"breeding");
      await page.getByRole("button",{name:"収穫の詳細を指定",exact:true}).click();
      const done=await click(page,page.locator("#confirm"),"/api/harvest");
      assert.equal(done.public.round,8);
      const saved=await page.request.post(new URL("/api/save",origin).href,{data:{}});
      assert.ok(saved.ok());
      const {save_text:savedText}=await saved.json();
      const reloaded=await load(savedText);
      assert.equal(reloaded.public.round,8);
      const final=reloaded.public.players[0];
      if(item.mud_patch) assert.deepEqual(final.card_animal_holdings.find(c=>c.card_id==="A011").animals,["boar"]);
      else assert.equal(final.farm[10].stable_animal,"boar");
    }finally{await page.close();}
  });
});
