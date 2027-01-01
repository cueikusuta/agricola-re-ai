"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
  owner,openSpace,playMinorWithUi,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const id="D058",setup="E2E_SETUP_D058";
const url=r=>new URL(r,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
test("D058 Gritter: R5 legal play, vegetable field count including newly sown and grain-only negative",{
  timeout:360000,
},async t=>{
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await connectBrowser({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];page.on("pageerror",e=>errors.push(e.message));
  await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page);
  const support=setupOccupation(setup,{wood:4,vegetable:3,grain:2,food:30});
  let view=(await dealWithCards(api,{players:2,cardIds:[id,setup],overrides:{[setup]:support}})).view;
  const quiet=v=>idleAction(v,["day_laborer","fishing","traveling_players","meeting_place"])??idleAction(v);
  async function reach(space,minRound=1){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.public.round>=minRound&&
      v.legal.includes(space)&&v.public.workers_placed[0]===0,quiet);
  }
  await reach("lessons");
  await reload(page);view=(await playOccupationWithUi(page,setup)).view;
  view=await finishHarvestApi(api,view);
  await reach("meeting_place");
  assert.ok(view.public.round<5);
  const denied=await page.request.post(url("/api/preview"),{data:{
    kind:"work",space:"meeting_place",detail:{PlayMinor:{card_id:id}},
  }});
  assert.ok(!denied.ok()||!(await denied.json()).legal,"early play is illegal");
  const cells=[];
  for(let i=0;i<3;i++){
    await reach("farmland");
    const cell=view.detail_hints.farmland.plow_cells[0];assert.ok(Number.isInteger(cell));
    await reload(page);await openSpace(page,"farmland");
    await page.locator("#cell").fill(String(cell));
    view=(await uiPost(page,"/api/play",()=>page.locator("#confirm").click())).view;
    assert.ok(actor(view).farm[cell].tile.Field);
    view=await finishHarvestApi(api,view);cells.push(cell);
  }
  await reach("meeting_place",5);
  const prior=owner(view).supply.wood;
  await reload(page);view=(await playMinorWithUi(page,id)).view;
  assert.ok(actor(view).played_cards.includes(id));
  assert.equal(actor(view).supply.wood,prior-1);
  view=await finishHarvestApi(api,view);
  async function replay(cell,crop){
    const raw=(await api("/api/save",{})).save_text;
    const saved=JSON.parse(raw);
    const work=saved.game.log.events.filter(e=>e.kind==="work"&&e.player===0)
      .map(e=>e.payload.Work.action);
    assert.equal(work.filter(a=>a.detail?.PlayMinor?.card_id===id).length,1);
    const last=work.at(-1);
    assert.equal(last.space,"grain_utilization");
    const sow=last.detail.SowDetailed??last.detail.Sow;
    assert.deepEqual(sow.plantings.map(({cell,crop})=>[cell,crop]),[[cell,crop]]);
    assert.equal(sow.baking?.length??sow.bake,0);
    assert.ok(saved.game.log.integrity_hash);
    const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
    assert.ok(response.ok(),await response.text());
    assert.deepEqual((await response.json()).public,view.public);
    const again=JSON.parse((await api("/api/save",{})).save_text);
    assert.deepEqual(again.game.public,saved.game.public);
    assert.deepEqual(again.game.log.events,saved.game.log.events);
    assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
    await reload(page);assert.deepEqual((await state(page)).public,view.public);
  }
  async function sow(cell,crop,expected){
    await reach("grain_utilization");
    const vegetables=p=>p.farm.filter(c=>c.tile?.Field?.crop==="vegetable").length;
    const standing=vegetables(owner(view));
    assert.equal(view.public.active_player,0);
    assert.ok(owner(view).played_cards.includes(id));
    assert.ok(!view.public.players[1].played_cards.includes(id));
    if(crop==="grain")assert.ok(standing>0,"grain control needs a standing vegetable field");
    else assert.equal(standing,expected-1);
    const pre={...owner(view).supply};
    await reload(page);await openSpace(page,"grain_utilization");
    await page.locator("#plants").fill(cell+":"+crop);
    const result=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
    const p=actor(result.view);
    assert.equal(p.farm[cell].tile.Field.crop,crop);
    assert.equal(vegetables(p),standing+Number(crop==="vegetable"));
    assert.equal(p.supply[crop],pre[crop]-1);
    assert.equal(p.supply.food,pre.food+expected);
    view=await finishHarvestApi(api,result.view);await replay(cell,crop);
  }
  await sow(cells[0],"vegetable",1);
  // At most one harvest can pass between the next uses, otherwise the
  // first field's crop would no longer be growing and the assertion fails.
  await sow(cells[1],"vegetable",2);
  await sow(cells[2],"grain",0);
  assert.deepEqual(errors,[]);
});
