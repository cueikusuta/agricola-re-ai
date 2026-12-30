"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {chromium}=require("playwright-core");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
 owner,openSpace,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const {animalCount}=require("./support/verify-batch7.cjs");
const url=r=>new URL(r,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
const stableCount=p=>p.farm.filter(c=>c.stable).length;

async function scenario(t,id){
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await chromium.launch({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];page.on("pageerror",e=>errors.push(e.message));
  await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page),setup="E2E_SETUP_"+id;
  const support=setupOccupation(setup,{wood:12,food:30});
  let view=(await dealWithCards(api,{players:4,cardIds:[id,setup],overrides:{[setup]:support}})).view;
  async function reach(space){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes(space),idleAction);
  }
  async function occ(c){
    await reach("lessons");await reload(page);view=(await playOccupationWithUi(page,c)).view;
    assert.ok(actor(view).played_cards.includes(c));view=await finishHarvestApi(api,view);
  }
  async function replay(){
    const raw=(await api("/api/save",{})).save_text,saved=JSON.parse(raw);
    const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
    assert.ok(response.ok(),await response.text());
    assert.deepEqual((await response.json()).public,view.public);
    const again=JSON.parse((await api("/api/save",{})).save_text);
    assert.deepEqual(again.game.public,saved.game.public);
    assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
    await reload(page);assert.deepEqual((await state(page)).public,view.public);
  }
  async function build(n,rewards){
    await reach("farm_expansion");
    const pre=owner(view);
    const counts=Object.fromEntries(["sheep","boar","cattle"].map(a=>[a,animalCount(pre,a)]));
    const cells=view.detail_hints.farm_expansion.stable_cells.slice(0,n);
    assert.equal(cells.length,n);
    await reload(page);await openSpace(page,"farm_expansion");
    await page.locator("#stables").fill(cells.join(","));
    const result=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
    assert.equal(result.payload.space,"farm_expansion");
    const p=actor(result.view);
    assert.equal(stableCount(p),stableCount(pre)+n);
    assert.equal(p.supply.wood,pre.supply.wood-2*n);
    for(const species of Object.keys(counts))
      assert.equal(animalCount(p,species),counts[species]+(rewards[species]??0),
        species+" actual housed reward, not just a transient grant");
    view=await finishHarvestApi(api,result.view);await replay();
  }
  await occ(setup);
  return{occ,build,replay,get view(){return view;},errors};
}
test("D166 Stable Milker: two separate single stables do not combine; same-turn double pays one cattle",{
  timeout:360000,
},async t=>{
  const ctx=await scenario(t,"D166");await ctx.occ("D166");
  await ctx.build(1,{});await ctx.build(1,{});await ctx.build(2,{cattle:1});
  assert.equal(stableCount(owner(ctx.view)),4);assert.deepEqual(ctx.errors,[]);
});
test("D168 Stockman: pre-play stable is not retroactive; actual second/third same turn and fourth pay each",{
  timeout:360000,
},async t=>{
  const ctx=await scenario(t,"D168");await ctx.build(1,{});
  await ctx.occ("D168");await ctx.build(2,{cattle:1,boar:1});await ctx.build(1,{sheep:1});
  assert.equal(stableCount(owner(ctx.view)),4);assert.deepEqual(ctx.errors,[]);
});
