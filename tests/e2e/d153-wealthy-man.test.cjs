"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {chromium}=require("playwright-core");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
 owner,openSpace,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const id="D153",setup="E2E_SETUP_D153",url=r=>new URL(r,BASE).href;
const harvests=[4,7,9,11,13,14];
const grainFields=p=>p.farm.filter(c=>c.tile?.Field?.crop==="grain"&&c.tile.Field.remaining>0).length;
const emptyFields=p=>p.farm.map((c,i)=>c.tile?.Field&&!c.tile.Field.crop&&c.tile.Field.remaining===0?i:-1).filter(i=>i>=0);
test("D153 Wealthy Man: six real harvests, field-count threshold positive and negative, canonical replay",{
  timeout:360000,
},async t=>{
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await chromium.launch({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];page.on("pageerror",e=>errors.push(e.message));
  await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page);
  const support=setupOccupation(setup,{food:30,grain:14});
  let view=(await dealWithCards(api,{players:4,cardIds:[id,setup],overrides:{[setup]:support}})).view;
  async function reach(space){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes(space),idleAction);
  }
  for(const card of [setup,id]){
    await reach("lessons");await reload(page);
    view=(await playOccupationWithUi(page,card)).view;view=await finishHarvestApi(api,view);
  }
  assert.ok(view.public.round<=4,"occupation must enter play before first harvest");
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
  const seen=[];
  for(let step=0;step<200&&!view.public.finished;step++){
    assert.equal(view.decision,null);
    assert.equal(view.harvest??null,null);
    const pre=owner(view),bonus=pre.bonus_points??0,round=view.public.round;
    let planted=grainFields(pre);
    // In R1–7 maintain only one growing field deliberately. It qualifies
    // for harvest one and not harvest two. Later build more fields legally
    // and sow them as the actual board availability permits.
    const target=round<=7?1:6;
    const fieldCount=pre.farm.filter(c=>c.tile?.Field).length;
    if(fieldCount<target&&view.legal.includes("farmland")){
      const cell=view.detail_hints.farmland.plow_cells[0];
      assert.ok(Number.isInteger(cell));await reload(page);await openSpace(page,"farmland");
      await page.locator("#cell").fill(String(cell));
      view=(await uiPost(page,"/api/play",()=>page.locator("#confirm").click())).view;
    }else if(planted<target&&emptyFields(pre).length&&pre.supply.grain>0&&view.legal.includes("grain_utilization")){
      const cells=emptyFields(pre).slice(0,Math.min(target-planted,pre.supply.grain));
      await reload(page);await openSpace(page,"grain_utilization");
      await page.locator("#plants").fill(cells.map(c=>c+":grain").join(","));
      view=(await uiPost(page,"/api/play",()=>page.locator("#confirm").click())).view;
      planted+=cells.length;
    }else{
      const a=idleAction(view);assert.ok(a);view=await api("/api/play",{space:a[0],detail:a[1]});
    }
    if(view.harvest){
      const ordinal=harvests.indexOf(round)+1;
      assert.ok(ordinal>0);
      const expected=Number(planted>=ordinal);
      assert.equal(view.harvest.preview.players[0].bonus_points??0,bonus+expected,
        "each actual harvest uses its pre-harvest growing grain-field count");
      view=await finishHarvestApi(api,view);
      assert.equal(owner(view).bonus_points??0,bonus+expected);
      seen.push({ordinal,planted,expected});
      await replay();
    }else assert.equal(owner(view).bonus_points??0,bonus);
  }
  assert.equal(view.public.finished,true);
  assert.deepEqual(seen.map(x=>x.ordinal),[1,2,3,4,5,6]);
  assert.equal(seen[0].planted,1);assert.equal(seen[0].expected,1);
  assert.equal(seen[1].planted,1);assert.equal(seen[1].expected,0);
  assert.deepEqual(errors,[]);
});
