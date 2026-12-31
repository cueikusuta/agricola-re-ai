"use strict";
const {test}=require("node:test");
const assert=require("node:assert/strict");
const {chromium}=require("playwright-core");
const origin=process.env.AGRICOLA_WEB_URL||"http://127.0.0.1:8787/";
test("stable extras are emitted by the actual optional action editor",async t=>{
 const bin=process.env.AGRICOLA_CHROME_BIN;
 const browser=await chromium.launch(bin?{executablePath:bin}:{channel:"chrome"});
 t.after(()=>browser.close());
 const page=await browser.newPage({viewport:{width:390,height:844}});
 await page.goto(origin);
 await page.waitForFunction(()=>state!==null&&!busy);
 await page.locator("#free").click();
 await page.locator("#freeKind").selectOption("RearrangeAnimals");
 await page.locator("#arrStables").fill("3:羊");
 await page.locator("#arrPet").selectOption("sheep");
 await page.locator("#arrStableExtras").fill("3:1");
 const payload=await page.evaluate(()=>editorPayload());
 assert.deepEqual(payload.action.RearrangeAnimals,{
  pasture:[],stables:[[3,"sheep"]],stable_extras:[[3,1]],pet:"sheep"
 });
 await page.locator("#arrStableExtras").fill("");
 const old=await page.evaluate(()=>editorPayload());
 assert.deepEqual(old.action.RearrangeAnimals.stable_extras,[]);
 await page.locator("#arrStableExtras").fill("3:-1");
 await assert.rejects(page.evaluate(()=>editorPayload()),/追加頭数/);
 await page.locator("#cancel").click();
});
test("stable board labels and market picker show and emit the additional stable slot",async t=>{
 const bin=process.env.AGRICOLA_CHROME_BIN;
 const browser=await chromium.launch(bin?{executablePath:bin}:{channel:"chrome"});
 t.after(()=>browser.close());
 const page=await browser.newPage({viewport:{width:390,height:844}});
 await page.goto(origin);
 await page.waitForFunction(()=>state!==null&&!busy);
 // Isolate the real DOM and payload encoder from server-side game setup.
 // The genuine E012 game/storage/placement proof is in the Rust Web tests.
 const rendered=await page.evaluate(()=>{
  const player=state.public.players[0];
  const shown={...player,farm:player.farm.map(c=>({...c}))};
  shown.farm[3]={...shown.farm[3],tile:"Empty",stable:true,stable_animal:"sheep",stable_extra:1};
  const full=renderFarmSquare(shown,3,false),mini=renderFarmSquare(shown,3,true);
  player.farm[3]={...player.farm[3],tile:"Empty",stable:true,stable_animal:null,stable_extra:0};
  player.farm[4]={...player.farm[4],tile:"Empty",stable:true,stable_animal:"boar",stable_extra:0};
  player.unfenced_stable_bonus=1;
  openWork("sheep_market");
  return {full:full.textContent,label:full.getAttribute("aria-label"),mini:mini.textContent};
 });
 assert.match(rendered.full,/羊 2頭/);
 assert.match(rendered.label,/羊 2頭/);
 assert.equal(rendered.mini,"🐑2");
 await page.locator('#farmPicker [data-mode="animalStable"]').click();
 await page.locator("#pickerAnimalCount").fill("2");
 await page.locator('#farmPicker [data-cell="3"]').click();
 assert.equal(await page.locator("#animalStables").inputValue(),"3,3");
 assert.deepEqual(await page.evaluate(()=>editorPayload().detail.Animals.to_stables),[3,3]);
 await page.locator('#farmPicker [data-cell="4"]').click();
 assert.match(await page.locator("#pickerPreview").textContent(),/置けません/);
 assert.equal(await page.locator("#animalStables").inputValue(),"3,3");
 await page.locator('#farmPicker [data-cell="3"]').click();
 assert.equal(await page.locator("#animalStables").inputValue(),"");
 await page.locator("#pickerAnimalCount").fill("3");
 await page.locator('#farmPicker [data-cell="3"]').click();
 assert.match(await page.locator("#pickerPreview").textContent(),/空き頭数/);
 assert.equal(await page.locator("#animalStables").inputValue(),"");
 await page.evaluate(()=>Object.assign(state.public.players[0].farm[3],{
  stable_animal:"sheep",stable_extra:0
 }));
 await page.locator("#pickerAnimalCount").fill("1");
 await page.locator('#farmPicker [data-cell="3"]').click();
 assert.equal(await page.locator("#animalStables").inputValue(),"3");
 assert.deepEqual(await page.evaluate(()=>editorPayload().detail.Animals.to_stables),[3]);
 await page.locator('#farmPicker [data-cell="3"]').click();
 await page.evaluate(()=>Object.assign(state.public.players[0].farm[3],{stable_extra:1}));
 await page.locator('#farmPicker [data-cell="3"]').click();
 assert.match(await page.locator("#pickerPreview").textContent(),/空き頭数/);
 assert.equal(await page.locator("#animalStables").inputValue(),"");
 await page.evaluate(()=>{
  const player=state.public.players[0];
  Object.assign(player.farm[3],{stable_animal:null,stable_extra:0});
  player.unfenced_stable_bonus=0;
 });
 await page.locator("#pickerAnimalCount").fill("2");
 await page.locator('#farmPicker [data-cell="3"]').click();
 assert.match(await page.locator("#pickerPreview").textContent(),/空き頭数/);
 assert.equal(await page.locator("#animalStables").inputValue(),"");
 await page.locator("#pickerAnimalCount").fill("1");
 await page.locator('#farmPicker [data-cell="3"]').click();
 assert.equal(await page.locator("#animalStables").inputValue(),"3");
 await page.locator("#cancel").click();
});
