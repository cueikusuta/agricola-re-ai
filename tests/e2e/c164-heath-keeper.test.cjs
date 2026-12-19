"use strict";
const {test}=require("node:test");
const assert=require("node:assert/strict");
const {readFileSync}=require("node:fs");
const {join}=require("node:path");
const {gunzipSync}=require("node:zlib");
const {chromium}=require("playwright-core");
const origin=process.env.AGRICOLA_WEB_URL||"http://127.0.0.1:8787/";
const fixture=JSON.parse(gunzipSync(readFileSync(join(__dirname,"fixtures/c164-heath-keeper.json.gz"))));
const onPost=(page,route)=>page.waitForResponse(r=>r.url()===new URL(route,origin).href&&r.request().method()==="POST");

test("C164 R9 final market: A066 grain, move boar, keep sheep, manual harvest and reload",async t=>{
  const bin=process.env.AGRICOLA_CHROME_BIN;
  const browser=await chromium.launch({...bin?{executablePath:bin}:{channel:"chrome"},headless:true});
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
    await page.locator("#loadGame").setInputFiles({name:"c164.json",mimeType:"application/json",buffer:Buffer.from(saveText)});
    const response=await waiting;
    assert.ok(response.ok(),await response.text());
    await page.waitForFunction(()=>!busy);
    return response.json();
  }
  await page.goto(origin);
  await page.waitForFunction(()=>state!==null&&!busy);
  await load(fixture.save_text);
  const space=page.locator('#actions button[data-space="pig_market"]');
  for(let i=0;i<8&&!await space.isVisible();i++) await page.locator("#actionNav").getByRole("button",{name:"次へ",exact:true}).click();
  await space.click();
  await page.locator("#pet").check();
  await page.locator("#discard").fill(String(fixture.pigs-1));
  const confirm=page.locator("#confirm");
  const receipt=await submit(confirm,"/api/play");
  assert.equal(receipt.decision.type,"c164_receipt");
  assert.equal(receipt.decision.pet,"boar");
  await page.getByText("既存家畜を整理してから羊を受け取る",{exact:true}).click();
  await page.getByLabel("既存家畜：厩（マス:種類:頭数）",{exact:true}).fill("9:boar:1");
  await page.getByLabel("既存家畜：家（sheep / boar / cattle / none）",{exact:true}).fill("none");
  const feeding=await submit(page.getByRole("button",{name:"この配置で羊を受け取る",exact:true}),"/api/decision");
  assert.equal(feeding.harvest.phase,"feeding");
  assert.equal(feeding.harvest.preview.players[0].supply.grain,fixture.grain+1);
  const chooseHarvest=page.getByRole("button",{name:"収穫の詳細を指定",exact:true});
  await chooseHarvest.click();
  const breeding=await submit(confirm,"/api/harvest");
  assert.equal(breeding.harvest.preview.players[0].pet,"sheep");
  assert.equal(breeding.harvest.preview.players[0].farm[9].stable_animal,"boar");
  await chooseHarvest.click();
  assert.equal((await submit(confirm,"/api/harvest")).public.round,10);
  const saved=await page.request.post(new URL("/api/save",origin).href,{data:{}});
  assert.ok(saved.ok());
  const reload=await load((await saved.json()).save_text);
  assert.equal(reload.public.round,10);
  assert.equal(reload.public.players[0].pet,"sheep");
  assert.equal(reload.public.players[0].farm[9].stable_animal,"boar");
});

test("C164: both orders for A066/D055 before a sheep, with and without harvest",async t=>{
  const scenes=JSON.parse(gunzipSync(readFileSync(join(__dirname,"fixtures/c164-heath-keeper-order.json.gz"))));
  const bin=process.env.AGRICOLA_CHROME_BIN;
  const browser=await chromium.launch({...bin?{executablePath:bin}:{channel:"chrome"},headless:true});
  t.after(()=>browser.close());
  for(const scene of scenes) for(const first of ["A066","D055"]){
    await t.test(`${scene.harvest?"R9 final worker":"ordinary worker"}: ${first} first`,async t=>{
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
          name:"c164-order.json",mimeType:"application/json",buffer:Buffer.from(saveText)
        });
        const response=await waiting;
        assert.ok(response.ok(),await response.text());
        await page.waitForFunction(()=>!busy);
        return response.json();
      }
      await page.goto(origin);
      await page.waitForFunction(()=>state!==null&&!busy);
      await load(scene.save_text);
      const space=page.locator('#actions button[data-space="pig_market"]');
      for(let i=0;i<8&&!await space.isVisible();i++) await page.locator("#actionNav").getByRole("button",{name:"次へ",exact:true}).click();
      await space.click();
      await page.locator("#pet").check();
      await page.locator("#discard").fill(String(scene.pigs-1));
      const confirm=page.locator("#confirm");
      const order=await submit(confirm,"/api/play");
      assert.equal(order.decision.type,"c164_trigger_order");
      assert.deepEqual(order.decision.cards,["D055","A066"]);
      const receipt=await submit(page.getByRole("button",{name:new RegExp(first+".*から$")}),"/api/decision");
      assert.equal(receipt.decision.type,"c164_receipt");
      assert.notEqual(receipt.decision.decision_id,order.decision.decision_id);
      const resolved=await submit(page.getByRole("button",{name:"新しい羊を放す",exact:true}),"/api/decision");
      const owner=scene.harvest?resolved.harvest.preview.players[0]:resolved.public.players[0];
      assert.equal(owner.supply.grain,scene.grain+1);
      assert.equal(owner.supply.food,scene.food+1);
      assert.equal(owner.pet,"boar");
      if(scene.harvest){
        assert.equal(resolved.harvest.phase,"feeding");
        const harvest=page.getByRole("button",{name:"収穫の詳細を指定",exact:true});
        await harvest.click();
        assert.equal((await submit(confirm,"/api/harvest")).harvest.phase,"breeding");
        await harvest.click();
        assert.equal((await submit(confirm,"/api/harvest")).public.round,10);
      }
      const saved=await page.request.post(new URL("/api/save",origin).href,{data:{}});
      assert.ok(saved.ok());
      const reload=await load((await saved.json()).save_text);
      assert.equal(reload.public.players[0].pet,"boar");
      assert.equal(reload.public.players[0].sheep_gained_excluding_breeding,1);
    });
  }
});

test("C164: ordered A017 accepts or declines before sheep on ordinary and R9 final work",async t=>{
  const scenes=JSON.parse(gunzipSync(readFileSync(join(__dirname,"fixtures/c164-heath-keeper-a017.json.gz"))));
  const bin=process.env.AGRICOLA_CHROME_BIN;
  const browser=await chromium.launch({...bin?{executablePath:bin}:{channel:"chrome"},headless:true});
  t.after(()=>browser.close());
  for(const scene of scenes) for(const first of [true,false]) for(const accept of [true,false]){
    await t.test(`${scene.harvest?"R9 final worker":"ordinary worker"}: A017 ${first?"first":"last"}; ${accept?"plow":"decline"}`,async t=>{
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
          name:"c164-a017.json",mimeType:"application/json",buffer:Buffer.from(saveText)
        });
        const response=await waiting;
        assert.ok(response.ok(),await response.text());
        await page.waitForFunction(()=>!busy);
        return response.json();
      }
      await page.goto(origin);
      await page.waitForFunction(()=>state!==null&&!busy);
      await load(scene.save_text);
      const space=page.locator('#actions button[data-space="pig_market"]');
      for(let i=0;i<8&&!await space.isVisible();i++) await page.locator("#actionNav").getByRole("button",{name:"次へ",exact:true}).click();
      await space.click();
      await page.locator("#pet").check();
      if(scene.pigs===2)await page.locator("#animalStables").fill("9");
      const confirm=page.locator("#confirm");
      const ordered=await submit(confirm,"/api/play");
      assert.equal(ordered.decision.type,"c164_trigger_order");
      assert.deepEqual(ordered.decision.cards,["D055","A066","A017"]);
      const orderedButton=id=>page.getByRole("button",{name:new RegExp(id+".*から$")});
      await orderedButton(first?"A017":"D055").click();
      const plow=await submit(orderedButton("A066"),"/api/decision");
      assert.equal(plow.decision.type,"additional_plow");
      assert.equal(plow.decision.source_card,"A017");
      assert.equal(plow.decision.c164_followup,true);
      await page.locator("#paidPlowDecision").click();
      const cell=plow.decision.valid_sites[0];
      assert.ok(Number.isInteger(cell));
      await page.locator("#paidPlowCell").selectOption(accept?String(cell):"decline");
      const receipt=await submit(confirm,"/api/decision");
      assert.equal(receipt.decision.type,"c164_receipt");
      assert.notEqual(receipt.decision.decision_id,plow.decision.decision_id);
      const after=await submit(page.getByRole("button",{name:"新しい羊を放す",exact:true}),"/api/decision");
      const owner=scene.harvest?after.harvest.preview.players[0]:after.public.players[0];
      assert.deepEqual(owner.farm[cell].tile,accept?{Field:{crop:null,remaining:0}}:"Empty");
      if(scene.harvest){
        const harvest=page.getByRole("button",{name:"収穫の詳細を指定",exact:true});
        await harvest.click();
        const breeding=await submit(confirm,"/api/harvest");
        assert.equal(breeding.harvest.phase,"breeding");
        await harvest.click();
        if(breeding.breeding_hints.eligible.some(x=>x.species==="boar")){
          await page.locator("#birth_boar").selectOption("Discard");
        }
        assert.equal((await submit(confirm,"/api/harvest")).public.round,10);
      }
      const saved=await page.request.post(new URL("/api/save",origin).href,{data:{}});
      assert.ok(saved.ok());
      const reload=await load((await saved.json()).save_text);
      assert.deepEqual(reload.public.players[0].farm[cell].tile,accept?{Field:{crop:null,remaining:0}}:"Empty");
      assert.equal(reload.public.players[0].sheep_gained_excluding_breeding,1);
    });
  }
});
