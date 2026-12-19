"use strict";
const {test}=require("node:test");
const assert=require("node:assert/strict");
const {readFileSync}=require("node:fs");
const {join}=require("node:path");
const {gunzipSync}=require("node:zlib");
const {chromium}=require("playwright-core");

const origin=process.env.AGRICOLA_WEB_URL||"http://127.0.0.1:8787/";
const fixture=JSON.parse(gunzipSync(readFileSync(join(__dirname,"fixtures/b082-asset-value-r4.json.gz"))));
const onPost=(page,route)=>page.waitForResponse(r=>r.url()===new URL(route,origin).href&&r.request().method()==="POST");

test("B082 is optional after manual feeding and breeding and only buys one building resource",async t=>{
  const bin=process.env.AGRICOLA_CHROME_BIN;
  const browser=await chromium.launch({...bin?{executablePath:bin}:{channel:"chrome"},headless:true});
  t.after(()=>browser.close());
  for(const buy of [true,false]){
    await t.test(buy?"buy wood":"decline",async t=>{
      const page=await browser.newPage({viewport:{width:390,height:844}});
      t.after(()=>page.close());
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
        await page.locator("#loadGame").setInputFiles({
          name:"b082-r4.json",mimeType:"application/json",buffer:Buffer.from(saveText)
        });
        const response=await waiting;
        assert.ok(response.ok(),await response.text());
        await page.waitForFunction(()=>!busy);
        return response.json();
      }
      await page.goto(origin);
      await page.waitForFunction(()=>state!==null&&!busy);
      await load(fixture.save_text);
      const spot=page.locator(`#actions button[data-space="${fixture.last_space}"]`);
      for(let i=0;i<8&&!await spot.isVisible();i++){
        await page.locator("#actionNav").getByRole("button",{name:"次へ",exact:true}).click();
      }
      const confirm=page.locator("#confirm");
      const chooseHarvest=page.getByRole("button",{name:"収穫の詳細を指定",exact:true});
      await spot.click();
      const feeding=await submit(confirm,"/api/play");
      assert.equal(feeding.harvest.phase,"feeding");
      assert.equal(feeding.decision,null);
      await chooseHarvest.click();
      const breeding=await submit(confirm,"/api/harvest");
      assert.equal(breeding.harvest.phase,"breeding");
      assert.equal(breeding.decision,null);
      await chooseHarvest.click();
      const offer=await submit(confirm,"/api/harvest");
      assert.equal(offer.decision.type,"asset_value_purchase");
      assert.deepEqual(offer.decision.options,[
        {purchase:"wood",food_cost:1},{purchase:"clay",food_cost:1},
        {purchase:"reed",food_cost:2},{purchase:"stone",food_cost:2}
      ]);
      const bad=await page.request.post(new URL("/api/decision",origin).href,{
        data:{decision_id:offer.decision.decision_id,b082_purchase:["wood","stone"]}
      });
      assert.equal(bad.ok(),false);
      const after=await submit(page.getByRole("button",{
        name:buy?"木材1を買う（食料1）":"辞退する",exact:true
      }),"/api/decision");
      assert.equal(after.public.round,5);
      assert.equal(after.decision,null);
      const supply=offer.public.players[0].supply;
      assert.equal(after.public.players[0].supply.wood,supply.wood+Number(buy));
      assert.equal(after.public.players[0].supply.food,supply.food-Number(buy));
      const saved=await page.request.post(new URL("/api/save",origin).href,{data:{}});
      assert.ok(saved.ok());
      const reload=await load((await saved.json()).save_text);
      assert.equal(reload.public.round,5);
      assert.deepEqual(reload.public.players[0].supply,after.public.players[0].supply);
    });
  }
});
