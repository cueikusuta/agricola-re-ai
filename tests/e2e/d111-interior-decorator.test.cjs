"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
  owner,openSpace,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const id="D111",setup="E2E_SETUP_D111";
const url=route=>new URL(route,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
const markers=p=>Object.entries(p.round_space_deliveries??{}).flatMap(([round,entries])=>
  entries.filter(x=>x.card_id===id).map(x=>({round:Number(round),payload:x.payload})))
  .sort((a,b)=>a.round-b.round);
test("D111 Interior Decorator: actual wood and clay renovations, overlapping deliveries and replay",{
  timeout:360000,
},async t=>{
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await connectBrowser({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];
  page.on("pageerror",error=>errors.push(error.message));
  await page.goto(BASE);
  await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page);
  const support=setupOccupation(setup,{clay:8,stone:8,reed:4,food:30});
  let view=(await dealWithCards(api,{players:2,cardIds:[id,setup],overrides:{[setup]:support}})).view;
  const quiet=v=>idleAction(v,["day_laborer","fishing","traveling_players","meeting_place"]);
  async function reach(space,round=1){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.public.round>=round&&
      v.legal.includes(space)&&v.public.workers_placed[0]===0,quiet);
  }
  await reach("lessons");
  await reload(page);
  view=(await playOccupationWithUi(page,setup)).view;
  view=await finishHarvestApi(api,view);
  await reach("lessons");
  await reload(page);
  view=(await playOccupationWithUi(page,id)).view;
  assert.ok(actor(view).played_cards.includes(id));
  view=await finishHarvestApi(api,view);
  assert.deepEqual(markers(owner(view)),[]);
  async function replay(){
    const raw=(await api("/api/save",{})).save_text;
    const saved=JSON.parse(raw);
    const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
    assert.ok(response.ok(),await response.text());
    assert.deepEqual((await response.json()).public,view.public);
    const again=JSON.parse((await api("/api/save",{})).save_text);
    assert.deepEqual(again.game.public,saved.game.public);
    assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
    await reload(page);
    assert.deepEqual((await state(page)).public,view.public);
  }
  const awarded=[];
  function assertMarkers(){
    const expected=awarded.flatMap(r=>Array.from({length:Math.min(6,14-r)},(_,i)=>r+i+1))
      .filter(round=>round>view.public.round).sort((a,b)=>a-b)
      .map(round=>({round,payload:{good:{good:"food",amount:1}}}));
    assert.deepEqual(markers(owner(view)),expected);
    assert.equal(view.public.players.slice(1).some(p=>markers(p).length),false);
  }
  for(const material of ["clay","stone"]){
    await reach("house_redevelopment",awarded.length?awarded[0]+1:1);
    const round=view.public.round;
    const before={...owner(view).supply};
    await reload(page);
    await openSpace(page,"house_redevelopment");
    await page.locator("#buy").selectOption("");
    const result=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
    assert.equal(result.payload.space,"house_redevelopment");
    const after=actor(result.view).supply;
    assert.equal(after[material],before[material]-2);
    assert.equal(after.reed,before.reed-1);
    assert.equal(after.food,before.food,"food is future only");
    awarded.push(round);
    view=await finishHarvestApi(api,result.view);
    assert.equal(view.public.round,round);
    assertMarkers();
    await replay();
  }
  let overlap=false;
  for(let i=0;i<8&&view.public.round<14&&markers(owner(view)).length;i++){
    const round=view.public.round;
    const count=markers(owner(view)).filter(e=>e.round===round+1).length;
    const before=owner(view).supply.food;
    let feed=0;
    for(let guard=0;guard<24&&view.public.round===round;guard++){
      if(view.harvest){
        const p=view.harvest.preview.players[0];
        feed=p.family*2;
        assert.ok(p.supply.food>=feed);
        view=await finishHarvestApi(api,view);
      }else{
        const a=quiet(view);assert.ok(a);
        view=await api("/api/play",{space:a[0],detail:a[1]});
      }
    }
    assert.equal(view.public.round,round+1);
    assert.equal(owner(view).supply.food,before-feed+count);
    if(count===2)overlap=true;
    assertMarkers();
    await replay();
  }
  assert.equal(overlap,true,"two actual renovations have overlapping food receipts");
  assert.deepEqual(markers(owner(view)),[]);
  assert.deepEqual(errors,[]);
});
