"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
  owner,placeWithUi,playOccupationWithUi,reload,setupOccupation,state}=require("./support/card-batch1.cjs");
const id="D147",setup="E2E_SETUP_D147";
const url=route=>new URL(route,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
const markers=p=>Object.entries(p.round_space_deliveries??{}).flatMap(([round,entries])=>
  entries.filter(x=>x.card_id===id).map(x=>({round:Number(round),payload:x.payload}))).sort((a,b)=>a.round-b.round);
test("D147 Trap Builder: real laborer schedule food/food/boar, legal pet capacity, R13 cap and replay",{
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
  const support=setupOccupation(setup,{food:30});
  let view=(await dealWithCards(api,{players:3,cardIds:[id,setup],overrides:{[setup]:support}})).view;
  const quiet=v=>idleAction(v,["day_laborer","fishing","traveling_players","meeting_place"]);
  async function reach(space,round=1){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.public.round>=round&&
      v.public.workers_placed[0]===0&&v.legal.includes(space),quiet);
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
  const schedule=round=>[
    {round:round+1,payload:{good:{good:"food",amount:1}}},
    {round:round+2,payload:{good:{good:"food",amount:1}}},
    {round:round+3,payload:{animal:{animal:"boar",amount:1}}},
  ].filter(x=>x.round<=14);
  async function laborer(round){
    await reach("day_laborer",round);
    const r=view.public.round,food=owner(view).supply.food;
    await reload(page);
    const result=await placeWithUi(page,"day_laborer");
    assert.equal(result.payload.space,"day_laborer");
    assert.equal(actor(result.view).supply.food,food+2);
    view=await finishHarvestApi(api,result.view);
    assert.equal(view.public.round,r);
    assert.deepEqual(markers(owner(view)),schedule(r));
    assert.equal(view.public.players.slice(1).some(p=>markers(p).length),false);
    await replay();
    return r;
  }
  const early=await laborer(1);
  assert.ok(early<=11);
  assert.equal(owner(view).pet??null,null,"legal empty house pet slot before boar receipt");
  for(let i=1;i<=3;i++){
    const round=view.public.round;
    const prior=owner(view).supply.food;
    let feed=0;
    for(let k=0;k<30&&view.public.round===round;k++){
      assert.equal(view.decision,null);
      if(view.harvest){
        const p=view.harvest.preview.players[0];
        feed=p.family*2;assert.ok(p.supply.food>=feed);
        view=await finishHarvestApi(api,view);
      }else{
        const a=quiet(view);assert.ok(a);
        view=await api("/api/play",{space:a[0],detail:a[1]});
      }
    }
    assert.equal(view.public.round,round+1);
    assert.equal(owner(view).supply.food,prior-feed+Number(i<=2));
    assert.deepEqual(markers(owner(view)),schedule(early).filter(x=>x.round>view.public.round));
    if(i===3)assert.equal(owner(view).pet,"boar","the scheduled boar is actually housed in the legal pet slot");
    await replay();
  }
  const late=await laborer(13);
  assert.equal(late,13);
  assert.deepEqual(markers(owner(view)),[{round:14,payload:{good:{good:"food",amount:1}}}]);
  await replay();
  assert.deepEqual(errors,[]);
});
