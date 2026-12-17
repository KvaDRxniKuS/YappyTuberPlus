import {editArtTopology} from "../../src/engine/artMeshTopology";
import {makeLayer,writeStates,readStates} from "../../src/engine/states";
import {test,expect,type Page} from "@playwright/test";
import {createDemoPreset,rootScript} from "../../src/data/demoPreset";
import {generateRegularArt} from "../../src/engine/artDeformation";
import {DEFAULT_BASE,type RigPreset} from "../../src/types";
function project(meshed=true):RigPreset{
 const preset=createDemoPreset();
 return {...preset,canvas:{width:400,height:300},modules:[],objects:[{
  ...preset.objects[0],id:"surface",name:"Проверка артмеша",kind:"shape",parentId:null,
  base:{...DEFAULT_BASE,x:100,y:80},pivot:{x:0,y:0},width:160,height:120,script:rootScript(),
  shape:{draw:true,fill:"#ffffff",stroke:"#000000",strokeWidth:0,items:[{id:"rect",kind:"rect",x:0,y:0,width:160,height:120,points:[],closed:true}]},
  artMesh:meshed?generateRegularArt(2,2,160,120):undefined,artPose:{},
 }]};
}
async function tabAction(page:Page,name:string,which:'first'|'last'='first'){
 const title=name.slice(name.indexOf(':')+1).trim();const tabs=page.getByRole('tab',{name:new RegExp('^'+title)});await tabs[which]().click({button:'right'});await page.getByRole('button',{name,exact:true}).click();
}
async function open(page:Page,preset:RigPreset){
 await page.addInitScript(value=>{if(!localStorage.getItem("yappytuberplus.preset.v2"))localStorage.setItem("yappytuberplus.preset.v2",JSON.stringify(value));},preset);
 await page.goto("/");await expect(page.locator(".tree-row")).toHaveCount(preset.objects.length);
 await page.locator(".tree-row").first().click();
 await page.getByTitle("Деформация артмеша (T)",{exact:true}).click();
 await page.getByTitle("Вписать сцену",{exact:true}).click();
}
async function meshMenu(page:Page,name:string){const label=name.startsWith('Копировать')?'Копировать':'Вставить';await page.getByLabel('Редактор артмеша',{exact:true}).getByRole('button',{name:`${label} ▾`,exact:true}).click();const popup=page.locator('.artmesh-popup');await expect(popup).toBeVisible();expect(await popup.evaluate(el=>el.parentElement===document.body)).toBe(true);await popup.getByRole('button',{name,exact:true}).click();}
const stored=(page:Page)=>page.evaluate(()=>JSON.parse(localStorage.getItem("yappytuberplus.preset.v2")!));
async function undo(page:Page){await page.locator(".scene-title").click();await page.keyboard.press("Control+z");}

test("App generation Cancel is inert; Apply replaces once and Ctrl+Z restores the mesh",async({page})=>{
 const preset=project();await open(page,preset);
 await page.getByRole("button",{name:"Сгенерировать артмеш",exact:true}).click();
 let dialog=page.getByRole("dialog",{name:"Генерация артмеша"});
 await dialog.getByLabel("Столбцов").fill("3");
 await dialog.getByRole("button",{name:"Отмена",exact:true}).click();
 expect((await stored(page)).objects[0].artMesh).toEqual(preset.objects[0].artMesh);
 await page.getByRole("button",{name:"Сгенерировать артмеш",exact:true}).click();
 dialog=page.getByRole("dialog",{name:"Генерация артмеша"});
 await dialog.getByLabel("Столбцов").fill("3");await dialog.getByRole("button",{name:"Заменить сетку",exact:true}).click();
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.vertices.length).toBe(12);
 await undo(page);
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh).toEqual(preset.objects[0].artMesh);
});

test("App pose and rest drags use distinct data and each gesture is one undo",async({page})=>{
 const preset=project();await open(page,preset);
 const canvas=page.locator(".scene-viewport canvas").first();const box=(await canvas.boundingBox())!;
 const viewport=await canvas.evaluate(el=>({width:el.clientWidth,height:el.clientHeight}));
 const zoom=Math.max(.05,Math.min((viewport.width-70)/400,(viewport.height-70)/300,2));
 const x=box.x+(viewport.width-400*zoom)/2+100*zoom,y=box.y+(viewport.height-300*zoom)/2+80*zoom;
 await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x+25,y+15,{steps:5});await page.mouse.up();
 await expect.poll(async()=>(await stored(page)).objects[0].artPose.v0?.x??0).toBeGreaterThan(0);
 expect((await stored(page)).objects[0].artMesh).toEqual(preset.objects[0].artMesh);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artPose).toEqual({});
 await page.getByTitle("Правка базы и топологии артмеша (R)",{exact:true}).click();
 const screen=await artToolScreen(page),start=screen.point(0,0);
 await page.mouse.move(start.x,start.y);await page.mouse.down();await page.mouse.move(start.x+20,start.y+10,{steps:4});await page.mouse.up();
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.vertices[0].rest.x).toBeGreaterThan(0);
 const changed=(await stored(page)).objects[0];expect(changed.artPose).toEqual({});expect(changed.artMesh.vertices[0].uv).toEqual({x:changed.artMesh.vertices[0].rest.x/160,y:changed.artMesh.vertices[0].rest.y/120});
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artMesh).toEqual(preset.objects[0].artMesh);
});

test("App copy/paste requires confirmation and replacement is undoable",async({page})=>{
 const preset=project();await open(page,preset);
 await meshMenu(page,'Копировать артмеш');
 await meshMenu(page,'Вставить артмеш…');
 const dialog=page.getByRole("dialog",{name:"Вставить артмеш",exact:true});
 await dialog.getByRole("button",{name:"Отмена",exact:true}).click();
 expect((await stored(page)).objects[0].artMesh).toEqual(preset.objects[0].artMesh);
 await meshMenu(page,'Вставить артмеш…');
 await dialog.getByRole("button",{name:"Заменить артмеш",exact:true}).click();
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.nextId).toBe(8);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artMesh).toEqual(preset.objects[0].artMesh);
});

test("App descendant preparation applies explicit scope and inheritance in one undo",async({page})=>{
 const preset=project(),base=preset.objects[0];
 preset.objects=[{...base,id:"root",name:"Деформер",kind:"group",artMesh:undefined},
  {...base,id:"child",name:"Прямой",parentId:"root",artMesh:undefined,deformParent:false},
  {...base,id:"grandchild",name:"Вложенный",parentId:"child",artMesh:undefined,deformParent:false}];
 await open(page,preset);
 await page.getByRole("button",{name:"Сгенерировать артмеш",exact:true}).click();
 await page.getByRole("tab",{name:"Потомки",exact:true}).click();
 const dialog=page.getByRole("dialog",{name:"Генерация артмеша"});
 await dialog.getByLabel("Область подготовки").selectOption("direct");
 await expect(dialog).toContainText("Будет обработано: 1");
 await dialog.getByLabel("Область подготовки").selectOption("all");
 await expect(dialog).toContainText("Будет обработано: 2");
 await dialog.getByText("Включить наследование деформации у обрабатываемых объектов",{exact:true}).click();
 await dialog.getByRole("button",{name:"Заменить сетку",exact:true}).click();
 await expect.poll(async()=>(await stored(page)).objects.filter((o:any)=>o.artMesh).length).toBe(2);
 const changed=await stored(page);expect(changed.objects[0].artMesh).toBeUndefined();
 expect(changed.objects.slice(1).every((o:any)=>o.deformParent===true)).toBe(true);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects.filter((o:any)=>o.artMesh).length).toBe(0);
 expect((await stored(page)).objects.slice(1).every((o:any)=>o.deformParent===false)).toBe(true);
});

test("App topology insertion is explicit and undo restores IDs UV and triangles",async({page})=>{
 const preset=project();await open(page,preset);
 await page.getByTitle("Правка базы и топологии артмеша (R)",{exact:true}).click();

 const canvas=page.locator(".scene-viewport canvas").first(),box=(await canvas.boundingBox())!;
 const viewport=await canvas.evaluate(el=>({width:el.clientWidth,height:el.clientHeight}));
 const zoom=Math.max(.05,Math.min((viewport.width-70)/400,(viewport.height-70)/300,2));
 await page.mouse.click(box.x+(viewport.width-400*zoom)/2+140*zoom,box.y+(viewport.height-300*zoom)/2+110*zoom);
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh?.vertices.length).toBe(5);
 expect((await stored(page)).objects[0].artMesh.vertices.at(-1).id).toBe("v4");
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artMesh).toEqual(preset.objects[0].artMesh);
});

test("rejected legacy file shows the blocking reason and keeps the current scene",async({page})=>{
 const current=project();await open(page,current);
 const old=project(false);Object.assign(old.objects[0],{mesh:{enabled:true}});
 await page.locator('input[type="file"][accept=".json,.yappy.json,application/json"]').setInputFiles({name:"legacy.yappy.json",mimeType:"application/json",buffer:Buffer.from(JSON.stringify(old))});
 const dialog=page.getByRole("dialog",{name:"Версии несовместимы",exact:true});
 await expect(dialog.getByRole("heading",{name:"Пресет не открыт",exact:true})).toBeVisible();
 await expect(dialog).toContainText("Почему пресет не открыт:");
 await expect(dialog).toContainText("Старый деформер: «Проверка артмеша»");
 await expect(dialog).toContainText("автоматического переноса нет");
 await expect(dialog).not.toContainText("Файл записан сборкой, которая знает больше этой");
 expect((await stored(page)).objects[0].artMesh).toEqual(current.objects[0].artMesh);
});

async function surfacePixel(page:Page){
 return page.locator(".scene-viewport canvas").first().evaluate((element)=>{
  const canvas=element as HTMLCanvasElement,w=canvas.clientWidth,h=canvas.clientHeight;
  const zoom=Math.max(.05,Math.min((w-70)/400,(h-70)/300,2));
  const x=(w-400*zoom)/2+130*zoom,y=(h-300*zoom)/2+105*zoom;
  return [...canvas.getContext("2d")!.getImageData(Math.floor(x*canvas.width/w),Math.floor(y*canvas.height/h),1,1).data].slice(0,3);
 });
}
test("structure eye immediately hides and restores pixels in stop and pause",async({page})=>{
 await open(page,project(false));
 await page.getByTitle("Стоп: нейтральная поза для расстановки, состояние анимации сбрасывается · Shift+K",{exact:true}).click();
 await expect(page.locator(".status-stopped")).toBeVisible();
 await expect.poll(()=>surfacePixel(page)).toEqual([255,255,255]);
 const eye=page.locator(".tree-row").first().locator(".tree-eye");
 await eye.click();await expect.poll(async()=>(await surfacePixel(page))[0]).toBeLessThan(200);
 await eye.click();await expect.poll(()=>surfacePixel(page)).toEqual([255,255,255]);
 // Leave stop, then enter ordinary pause; no ticks should be needed for the eye.
 await page.getByTitle("Продолжить · K",{exact:true}).click();
 await page.getByTitle("Пауза · K",{exact:true}).click();
 await eye.click();await expect.poll(async()=>(await surfacePixel(page))[0]).toBeLessThan(200);
 await eye.click();await expect.poll(()=>surfacePixel(page)).toEqual([255,255,255]);
});
test("hidden group children stay fully hidden rather than becoming stop ghosts",async({page})=>{
 const preset=project(false),child=preset.objects[0];
 preset.objects=[{...child,id:"root",kind:"group",name:"Группа"},{...child,parentId:"root"}];
 await open(page,preset);
 await page.getByTitle("Стоп: нейтральная поза для расстановки, состояние анимации сбрасывается · Shift+K",{exact:true}).click();
 await expect.poll(()=>surfacePixel(page)).toEqual([255,255,255]);
 const eye=page.locator(".tree-row").first().locator(".tree-eye");
 await eye.click();await expect.poll(async()=>(await surfacePixel(page))[0]).toBeLessThan(70);
 await eye.click();await expect.poll(()=>surfacePixel(page)).toEqual([255,255,255]);
});
test("manual tracing starts empty, creates points and connects without losing vertices",async({page})=>{
 await open(page,project(false));
 await page.keyboard.press("KeyR");await page.getByTitle("Вписать сцену",{exact:true}).click();
 await expect(page.getByRole("button",{name:"Создать вручную",exact:true})).toHaveCount(0);
 await expect(page.getByLabel("Выделение вершин артмеша")).toHaveCount(0);
 const canvas=page.locator(".scene-viewport canvas").first(),box=(await canvas.boundingBox())!;
 for(const [x,y] of [[.4,.4],[.6,.4],[.6,.6],[.4,.6],[.5,.5]])await page.mouse.click(box.x+box.width*x,box.y+box.height*y);
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh?.vertices.length).toBe(5);

 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.triangles.length).toBe(4);
 const mesh=(await stored(page)).objects[0].artMesh;expect(new Set(mesh.triangles.flat()).size).toBe(5);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artMesh.vertices.length).toBe(4);
 await page.getByRole("button",{name:"Закрыть панель артмеша"}).click();await expect(page.getByRole("complementary",{name:"Редактор артмеша"})).toHaveCount(0);
 await page.getByRole("button",{name:"Панель артмеша",exact:true}).click();await expect(page.getByRole("complementary",{name:"Редактор артмеша"})).toBeVisible();
});
test("mesh editing keeps V M L inside editor, moves a new point with UV and erases via Alt",async({page})=>{
 await open(page,project());await page.keyboard.press("KeyR");await page.getByTitle("Вписать сцену",{exact:true}).click();
 const canvas=page.locator(".scene-viewport canvas").first(),box=(await canvas.boundingBox())!;
 const w=box.width,h=box.height,z=Math.max(.05,Math.min((w-70)/400,(h-70)/300,2));
 const point=(x:number,y:number)=>({x:box.x+(w-400*z)/2+x*z,y:box.y+(h-300*z)/2+y*z});
 const p=point(140,110);
 await page.mouse.click(p.x,p.y);
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.vertices.length).toBe(5);
 for(const code of ["KeyM","KeyL","KeyV"]){
  await page.keyboard.press(code);
  await expect(page.getByTitle("Правка базы и топологии артмеша (R)",{exact:true})).toHaveClass("active");
  await expect(page.getByRole("complementary",{name:"Редактор артмеша"})).toBeVisible();
 }
 await page.mouse.move(p.x,p.y);await page.mouse.down();await page.mouse.move(p.x+15,p.y+10,{steps:5});await page.mouse.up();
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.vertices[4].rest.x).toBeGreaterThan(40);
 const changed=(await stored(page)).objects[0],v=changed.artMesh.vertices[4];
 expect(v.uv.x).toBeCloseTo(v.rest.x/160);expect(v.uv.y).toBeCloseTo(v.rest.y/120);expect(Object.values(changed.artPose).every((p:any)=>p.x===0&&p.y===0)).toBe(true);
 await page.keyboard.down("Alt");await page.mouse.click(p.x+15,p.y+10);await page.keyboard.up("Alt");
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.vertices.length).toBe(4);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artMesh.vertices.length).toBe(5);
});
test("rest edits rebuild edges and angled symmetry reflects movement with one undo",async({page})=>{
 const preset=project();preset.objects[0].height=160;preset.objects[0].artMesh=generateRegularArt(2,2,160,160);
 await open(page,preset);await page.keyboard.press("KeyR");await page.getByTitle("Вписать сцену",{exact:true}).click();
 await page.getByRole("button",{name:"Симметрия артмеша",exact:true}).click();
 await page.getByRole("button",{name:"Симметрия артмеша",exact:true}).hover();
 await page.getByLabel("Угол симметрии артмеша").fill("45");await page.getByLabel("Угол симметрии артмеша").blur();
 await page.getByTitle("Вписать сцену",{exact:true}).click();
 const canvas=page.locator(".scene-viewport canvas").first(),box=(await canvas.boundingBox())!;
 const z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2));
 const x=box.x+(box.width-400*z)/2+100*z,y=box.y+(box.height-300*z)/2+80*z;
 await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x+20,y+10,{steps:6});await page.mouse.up();
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.vertices[0].rest.x).toBeGreaterThan(5);
 const mesh=(await stored(page)).objects[0].artMesh,a=mesh.vertices[0].rest,b=mesh.vertices[3].rest;
 expect(b.x).toBeCloseTo(160-a.y);expect(b.y).toBeCloseTo(160-a.x);
 expect(new Set(mesh.triangles.flat()).size).toBe(4);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artMesh).toEqual(preset.objects[0].artMesh);
});
test("Alt edge deletion creates a persistent excluded surface",async({page})=>{
 const preset=project();await open(page,preset);await page.keyboard.press("KeyR");await page.getByTitle("Вписать сцену",{exact:true}).click();
 const canvas=page.locator(".scene-viewport canvas").first(),box=(await canvas.boundingBox())!;
 const z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2));
 const x=box.x+(box.width-400*z)/2+180*z,y=box.y+(box.height-300*z)/2+140*z;
 await page.keyboard.down("Alt");await page.mouse.click(x,y);await page.keyboard.up("Alt");
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.triangles).not.toEqual(preset.objects[0].artMesh!.triangles);
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.triangles.length).toBe(0);
 const mesh=(await stored(page)).objects[0].artMesh;expect(mesh.vertices).toHaveLength(4);expect(mesh.excludedFaces).toHaveLength(2);
});
test("mesh panel preserves panned zoomed camera and mesh modes can be exited",async({page})=>{
 await open(page,project());
 const canvas=page.locator(".scene-viewport canvas").first(),box=(await canvas.boundingBox())!;
 await page.mouse.move(box.x+box.width/2,box.y+box.height/2);await page.mouse.wheel(0,150);
 await page.mouse.move(box.x+80,box.y+80);await page.mouse.down({button:"middle"});await page.mouse.move(box.x+105,box.y+100,{steps:4});await page.mouse.up({button:"middle"});
 const zoom=await page.locator(".zoom-control b").innerText();
 const whiteOrigin=()=>canvas.evaluate(el=>{
  const c=el as HTMLCanvasElement,ctx=c.getContext("2d")!,data=ctx.getImageData(0,0,c.width,c.height).data;
  let x=c.width,y=c.height;
  for(let row=0;row<c.height;row++)for(let col=0;col<c.width;col++){const i=(row*c.width+col)*4;if(data[i]===255&&data[i+1]===255&&data[i+2]===255){x=Math.min(x,col);y=Math.min(y,row);}}
  return {x,y};
 });
 const before=await whiteOrigin();
 await page.getByRole("button",{name:"Панель артмеша",exact:true}).click();
 await expect(page.getByRole("complementary",{name:"Редактор артмеша"})).toHaveCount(0);
 await expect.poll(whiteOrigin).toEqual(before);await expect(page.locator(".zoom-control b")).toHaveText(zoom);
 await page.getByRole("button",{name:"Панель артмеша",exact:true}).click();
 await expect(page.getByRole("complementary",{name:"Редактор артмеша"})).toBeVisible();
 await expect.poll(whiteOrigin).toEqual(before);await expect(page.locator(".zoom-control b")).toHaveText(zoom);
 await page.keyboard.press("Escape");await expect(page.getByRole("complementary",{name:"Редактор артмеша"})).toHaveCount(0);
 await page.keyboard.press("KeyR");await page.getByTitle("Вписать сцену",{exact:true}).click();await expect(page.getByRole("complementary",{name:"Редактор артмеша"})).toBeVisible();
 await page.keyboard.press("KeyR");await page.getByTitle("Вписать сцену",{exact:true}).click();await expect(page.getByRole("complementary",{name:"Редактор артмеша"})).toHaveCount(0);
 await page.keyboard.press("KeyT");await page.keyboard.press("Escape");
 await expect(page.getByRole("complementary",{name:"Редактор артмеша"})).toHaveCount(0);
});
test("brush has mirrored static strokes, dynamic pickup and one-step undo",async({page})=>{
 const preset=project();preset.objects[0].artMesh=generateRegularArt(5,2,160,120);
 await open(page,preset);
 await page.keyboard.press("KeyM");await page.keyboard.press("KeyB");
 const brush=page.getByRole("button",{name:"Кисть артмеша",exact:true});await expect(brush).toHaveClass("active");await brush.hover();
 await page.getByLabel("Радиус кисти артмеша").fill("25");await page.getByLabel("Жёсткость кисти артмеша").fill("1");
 await page.getByRole("button",{name:"Симметрия артмеша",exact:true}).click();
 const canvas=page.locator(".scene-viewport canvas").first(),box=(await canvas.boundingBox())!;
 const z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2));
 const x=box.x+(box.width-400*z)/2+100*z,y=box.y+(box.height-300*z)/2+80*z;
 await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x+10*z,y+5*z,{steps:4});await page.mouse.up();
 await expect.poll(async()=>(await stored(page)).objects[0].artPose.v0?.x??0).toBeGreaterThan(5);
 const first=(await stored(page)).objects[0].artPose;expect(first.v4.x).toBeCloseTo(-first.v0.x);expect(first.v4.y).toBeCloseTo(first.v0.y);
 expect(first.v2).toBeUndefined();await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artPose).toEqual({});
 await page.getByRole("button",{name:"Симметрия артмеша",exact:true}).click();
 await brush.hover();await page.getByLabel("Режим кисти артмеша").selectOption("dynamic");
 await page.mouse.move(box.x+box.width-15,box.y+30);
 await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x+85*z,y,{steps:20});await page.mouse.up();
 await expect.poll(async()=>(await stored(page)).objects[0].artPose.v2?.x??0).toBeGreaterThan(0);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artPose).toEqual({});
});
test("brush recording in layer key is undone in one step and key context menu copies replaces mirrors",async({page})=>{
 test.setTimeout(60000);
 const preset=project(),object=preset.objects[0],layer=makeLayer(0,"test");layer.poses=[{at:0,pose:{}},{at:1,pose:{}}];
 object.script=writeStates(object.script,{layers:[layer]},object).script;
 await open(page,preset);await page.getByRole("tab",{name:/^Состояния/}).click();
 await expect(page.locator(".states-key")).toHaveCount(2);
 const brush=page.getByRole("button",{name:"Кисть артмеша",exact:true});await brush.click();await brush.hover();await page.getByLabel("Радиус кисти артмеша").fill("25");await brush.click();
 const canvas=page.locator(".scene-viewport canvas").first(),box=(await canvas.boundingBox())!;
 const z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2)),x=box.x+(box.width-400*z)/2+100*z,y=box.y+(box.height-300*z)/2+80*z;
 await page.mouse.move(box.x+box.width-15,box.y+30);
 await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x+15*z,y+10*z,{steps:5});await page.mouse.up();
 const points=async()=>readStates((await stored(page)).objects[0].script).layers[0].poses[0].points;
 await expect.poll(async()=>(await points())?.v0?.[0]??0).toBeGreaterThan(0);
 await expect.poll(async()=>(await stored(page)).objects[0].artPose).toEqual({});
 const recorded=await points();await undo(page);
 await expect.poll(points).toBeUndefined();
 await page.keyboard.press("Control+Shift+z");await expect.poll(points).toEqual(recorded);
 await page.locator(".states-key").first().click({button:"right",timeout:5000});await page.getByRole("button",{name:"Копировать ключ",exact:true}).click({timeout:5000});
 await page.locator(".states-key").last().click({button:"right",timeout:5000});await page.getByRole("button",{name:"Вставить ключ (заменить)",exact:true}).click();
 await expect.poll(async()=>readStates((await stored(page)).objects[0].script).layers[0].poses[1].points).toEqual(recorded);
 await page.locator(".states-key").last().click({button:"right",timeout:5000});await page.getByRole("button",{name:"Отразить ключ: вертикаль",exact:true}).click();
 await expect.poll(async()=>readStates((await stored(page)).objects[0].script).layers[0].poses[1].points?.v1?.[0]??0).toBeLessThan(0);
 const track=page.locator(".states-track"),trackBox=(await track.boundingBox())!;
 await track.click({button:"right",position:{x:trackBox.width*.5,y:8}});
 await page.getByRole("button",{name:"Вставить ключ сюда",exact:true}).click();
 await expect.poll(async()=>readStates((await stored(page)).objects[0].script).layers[0].poses.length).toBe(3);
 const inserted=readStates((await stored(page)).objects[0].script).layers[0].poses.find(p=>p.at!==0&&p.at!==1);expect(inserted?.at).toBeCloseTo(.5,2);expect(inserted?.points).toEqual(recorded);

});
test("source picker selects individual ancestors or unrelated surfaces",async({page})=>{
 const preset=project(),base=preset.objects[0];
 preset.objects=[{...base,id:"face",name:"Лицо",kind:"group"},{...base,id:"mask",name:"Маска",kind:"group",parentId:"face"},{...base,id:"eye",name:"Глаз",parentId:"mask",deformParent:true,deformSources:["face"]},{...base,id:"other",name:"Другой",kind:"group"}];
 await open(page,preset);await page.locator(".tree-row").filter({hasText:"Глаз"}).click();await page.getByRole("tab",{name:/^Параметры/}).click();
 const sources=page.getByRole("group",{name:"Источники деформации"});
 await expect(sources.getByRole("button",{name:"Лицо",exact:true})).toHaveAttribute("aria-pressed","true");
 await expect(sources.getByRole("button",{name:"Маска",exact:true})).toHaveAttribute("aria-pressed","false");
 await page.getByLabel("Показать все слои",{exact:true}).check();await sources.getByRole("button",{name:"Другой",exact:true}).click();
 await expect.poll(async()=>(await stored(page)).objects.find((o:any)=>o.id==="eye").deformSources).toEqual(["face","other"]);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects.find((o:any)=>o.id==="eye").deformSources).toEqual(["face"]);
});
test("manual face choice and deletion persist through a rest drag and undo",async({page})=>{
 await open(page,project());await page.keyboard.press("KeyR");await page.getByTitle("Вписать сцену",{exact:true}).click();
 const canvas=page.locator(".scene-viewport canvas").first(),box=(await canvas.boundingBox())!;
 const z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2));
 const p=(x:number,y:number)=>({x:box.x+(box.width-400*z)/2+x*z,y:box.y+(box.height-300*z)/2+y*z});
 const center=p(180,140);await page.keyboard.down("Alt");await page.mouse.click(center.x,center.y);await page.keyboard.up("Alt");
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.triangles.length).toBe(0);
 await page.keyboard.down("Shift");for(const [x,y] of [[100,80],[260,80],[100,200]]){const q=p(x,y);await page.mouse.click(q.x,q.y);}await page.keyboard.up("Shift");
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.triangles.length).toBe(1);
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.manualFaces.length).toBe(1);
 await page.getByRole("button",{name:"Снять выделение",exact:true}).click();const start=p(100,80);
 await page.mouse.move(start.x,start.y);await page.mouse.down();await page.mouse.move(start.x+5*z,start.y+5*z,{steps:4});await page.mouse.up();
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.vertices[0].rest.x).toBeGreaterThan(0);
 expect((await stored(page)).objects[0].artMesh.triangles).toHaveLength(1);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artMesh.vertices[0].rest.x).toBe(0);
});
test("rest surface matches base vertices and tracing shows a root with an empty mesh and zero opacity",async({page})=>{
 const preset=project();preset.objects[0].artPose={v0:{x:60,y:50}};
 await open(page,preset);await page.keyboard.press("KeyR");await page.getByTitle("Вписать сцену",{exact:true}).click();
 const pixel=()=>page.locator(".scene-viewport canvas").first().evaluate(el=>{
  const c=el as HTMLCanvasElement,w=c.clientWidth,h=c.clientHeight,z=Math.max(.05,Math.min((w-70)/400,(h-70)/300,2));
  const x=(w-400*z)/2+110*z,y=(h-300*z)/2+85*z;
  return [...c.getContext("2d")!.getImageData(Math.floor(x*c.width/w),Math.floor(y*c.height/h),1,1).data].slice(0,3);
 });
 await expect.poll(async()=>(await pixel())[0]).toBeGreaterThan(240);
 const hidden=project();hidden.objects[0].base.opacity=0;hidden.objects[0].artMesh={schema:1,nextId:0,vertices:[],triangles:[]};
 await page.evaluate(value=>localStorage.setItem("yappytuberplus.preset.v2",JSON.stringify(value)),hidden);
 // open() init script restores its input on reload, so install the new source explicitly.
 await page.addInitScript(value=>localStorage.setItem("yappytuberplus.preset.v2",JSON.stringify(value)),hidden);
 await page.reload();await page.locator(".tree-row").first().click();await page.keyboard.press("KeyR");await page.getByTitle("Вписать сцену",{exact:true}).click();await page.getByTitle("Вписать сцену",{exact:true}).click();
 const check=page.getByLabel("Показывать исходник для обводки",{exact:true});await expect(check).toBeChecked();
 const shown=(await pixel())[0];await check.uncheck();await expect.poll(async()=>(await pixel())[0]).toBeLessThan(shown-20);
});
test("Ctrl vertex series builds ordered priority edges, survives drag and supports erase undo",async({page})=>{
 await open(page,project());await page.keyboard.press("KeyR");await page.getByTitle("Вписать сцену",{exact:true}).click();
 const canvas=page.locator(".scene-viewport canvas").first(),box=(await canvas.boundingBox())!;
 const z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2));
 const p=(x:number,y:number)=>({x:box.x+(box.width-400*z)/2+(100+x)*z,y:box.y+(box.height-300*z)/2+(80+y)*z});
 const click=async(x:number,y:number)=>{const q=p(x,y);await page.mouse.click(q.x,q.y);};
 await page.getByRole("button",{name:"Ручные рёбра",exact:true}).click();await page.keyboard.down("Control");await click(160,0);await click(0,120);await click(0,0);await page.keyboard.up("Control");
 const mesh=async()=>(await stored(page)).objects[0].artMesh;
 await expect.poll(async()=>(await mesh()).manualEdges).toEqual([["v1","v2"],["v2","v0"]]);
 expect((await mesh()).manualFaces).toBeUndefined();expect((await mesh()).triangles.some((f:string[])=>f.includes("v1")&&f.includes("v2"))).toBe(true);
 await undo(page);await expect.poll(async()=>(await mesh()).manualEdges).toEqual([["v1","v2"]]);
 await page.keyboard.press("Control+Shift+z");await expect.poll(async()=>(await mesh()).manualEdges.length).toBe(2);
 // New modifier series must start a new path, not connect back to the old anchor.
 await page.keyboard.down("Control");await click(160,120);await click(160,0);await page.keyboard.up("Control");
 await expect.poll(async()=>(await mesh()).manualEdges.length).toBe(3);
 expect((await mesh()).manualEdges.some((e:string[])=>e.includes("v0")&&e.includes("v3"))).toBe(false);
 await page.getByRole("button",{name:"Ручные рёбра",exact:true}).click();if(await page.getByRole("button",{name:"Снять выделение",exact:true}).isVisible())await page.getByRole("button",{name:"Снять выделение",exact:true}).click();
 const start=p(160,0);await page.mouse.move(start.x,start.y);await page.mouse.down();await page.mouse.move(start.x-10*z,start.y+5*z,{steps:4});await page.mouse.up();
 await expect.poll(async()=>(await mesh()).vertices[1].rest.x).toBeLessThan(160);
 expect((await mesh()).triangles.some((f:string[])=>f.includes("v1")&&f.includes("v2"))).toBe(true);
 await page.keyboard.down("Alt");await click(75,62.5);await page.keyboard.up("Alt");
 await expect.poll(async()=>(await mesh()).manualEdges.some((e:string[])=>e.includes("v1")&&e.includes("v2"))).toBe(false);
 await undo(page);await expect.poll(async()=>(await mesh()).manualEdges.some((e:string[])=>e.includes("v1")&&e.includes("v2"))).toBe(true);
});
test("new point inside a deleted triangle reconnects immediately and one undo restores the cut",async({page})=>{
 const preset=project();preset.objects[0]=editArtTopology(preset.objects[0],{type:"removeFace",ids:["v0","v1","v3"]});
 await open(page,preset);await page.keyboard.press("KeyR");await page.getByTitle("Вписать сцену",{exact:true}).click();
 const canvas=page.locator(".scene-viewport canvas").first(),box=(await canvas.boundingBox())!;
 const z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2));
 await page.mouse.click(box.x+(box.width-400*z)/2+200*z,box.y+(box.height-300*z)/2+100*z);
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.vertices.length).toBe(5);
 const mesh=(await stored(page)).objects[0].artMesh;
 expect(mesh.triangles.some((f:string[])=>f.includes("v4"))).toBe(true);expect(mesh.excludedFaces).toEqual([]);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artMesh).toEqual(preset.objects[0].artMesh);
});
test("auto-lines button uses marquee-selected points and then all points when deselected",async({page})=>{
 const preset=project();let object=editArtTopology(preset.objects[0],{type:"removeEdge",ids:["v0","v3"]});
 object=editArtTopology(object,{type:"create",point:{x:100,y:20}});preset.objects[0]=object;
 await open(page,preset);await page.keyboard.press("KeyR");await page.getByTitle("Вписать сцену",{exact:true}).click();await page.keyboard.press("KeyM");
 const canvas=page.locator(".scene-viewport canvas").first(),box=(await canvas.boundingBox())!;
 const z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2));
 const p=(x:number,y:number)=>({x:box.x+(box.width-400*z)/2+(100+x)*z,y:box.y+(box.height-300*z)/2+(80+y)*z});
 const a=p(95,15),b=p(105,25);await page.mouse.move(a.x,a.y);await page.mouse.down();await page.mouse.move(b.x,b.y,{steps:4});await page.mouse.up();
 const button=page.getByRole("button",{name:"Создать автолинии",exact:true});await button.click();
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.excludedFaces.length).toBe(1);
 let mesh=(await stored(page)).objects[0].artMesh;expect(mesh.triangles.some((f:string[])=>f.includes("v4"))).toBe(true);
 await page.getByRole("button",{name:"Снять выделение",exact:true}).click();await button.click();
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.excludedFaces.length).toBe(0);
 mesh=(await stored(page)).objects[0].artMesh;expect(new Set(mesh.triangles.flat()).size).toBe(5);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artMesh.excludedFaces.length).toBe(1);
});

test("independent brush stays outside mesh editor and preserves rest mode",async({page})=>{
 const preset=project();await open(page,preset);
 await page.getByTitle("Деформация артмеша (T)",{exact:true}).click();
 const brush=page.getByRole("button",{name:"Кисть артмеша",exact:true});await expect(brush).toBeVisible();
 await page.keyboard.press("KeyB");await expect(brush).toHaveClass("active");
 await expect(page.getByTitle("Деформация артмеша (T)",{exact:true})).not.toHaveClass("active");
 await page.getByTitle("Вписать сцену",{exact:true}).click();
 const canvas=page.locator(".scene-viewport canvas").first(),box=(await canvas.boundingBox())!;
 const z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2));
 const x=box.x+(box.width-400*z)/2+100*z,y=box.y+(box.height-300*z)/2+80*z;
 await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x+12*z,y+6*z,{steps:4});await page.mouse.up();
 await expect.poll(async()=>(await stored(page)).objects[0].artPose.v0?.x??0).toBeGreaterThan(0);
 expect((await stored(page)).objects[0].artMesh).toEqual(preset.objects[0].artMesh);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artPose).toEqual({});
 await page.keyboard.press("KeyR");await page.getByTitle("Вписать сцену",{exact:true}).click();await page.keyboard.press("KeyB");
 await page.getByRole("button",{name:"Панель артмеша",exact:true}).click();
 await expect(page.getByTitle("Правка базы и топологии артмеша (R)",{exact:true})).toHaveClass("active");
 await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x+12*z,y+6*z,{steps:4});await page.mouse.up();
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.vertices[0].rest.x).toBeGreaterThan(0);
 expect((await stored(page)).objects[0].artPose).toEqual({});
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artMesh).toEqual(preset.objects[0].artMesh);
});

test("independent brush edits shape path without generating a mesh and undoes one stroke",async({page})=>{
 const preset=project(false);preset.objects[0].shape!.items=[{id:"path",kind:"path",points:[{x:0,y:0},{x:160,y:0},{x:160,y:120},{x:0,y:120}],closed:true}];
 await open(page,preset);await page.getByTitle("Деформация артмеша (T)",{exact:true}).click();await page.keyboard.press("KeyB");
 await page.getByTitle("Вписать сцену",{exact:true}).click();
 const before=(await stored(page)).objects[0].shape;
 const canvas=page.locator(".scene-viewport canvas").first(),box=(await canvas.boundingBox())!;
 const z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2));
 const x=box.x+(box.width-400*z)/2+100*z,y=box.y+(box.height-300*z)/2+80*z;
 await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x+12*z,y+6*z,{steps:4});await page.mouse.up();
 await expect.poll(async()=>(await stored(page)).objects[0].shape.items[0].points[0].x).toBeGreaterThan(0);
 expect((await stored(page)).objects[0].artMesh).toBeUndefined();
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].shape.items[0].points).toEqual(before.items[0].points);
});

test("deleting the last state layer clears its preview without closing the panel",async({page})=>{
 const preset=project(),object=preset.objects[0],layer=makeLayer(0,"test");
 layer.poses=[{at:0,pose:{x:45},points:{v0:[30,20]}}];
 object.script=writeStates(object.script,{layers:[layer]},object).script;
 preset.objects.push({...structuredClone(object),id:"child",name:"Дочерняя поверхность",parentId:object.id,deformParent:true,deformSources:[object.id],script:rootScript(),base:{...object.base,x:120,y:100},width:80,height:60,artMesh:generateRegularArt(2,2,80,60)});
 await open(page,preset);
 const canvas=page.locator(".scene-viewport canvas").first();
 await page.mouse.move(0,0);
 const box=(await canvas.boundingBox())!;
 const shot=()=>page.screenshot({clip:{...box,height:Math.min(box.height,450)}});
 const before=await shot();
 await page.getByRole("tab",{name:/^Состояния/}).click();
 await expect(page.locator(".states-key")).toHaveCount(1);
 await expect.poll(async()=>(await shot()).equals(before)).toBe(false);
 await page.getByRole('tab',{name:/^Поведение/}).click();await expect.poll(async()=>(await shot()).equals(before)).toBe(true);
 await page.getByRole('tab',{name:/^Состояния/}).click();await expect.poll(async()=>(await shot()).equals(before)).toBe(false);
 await page.getByTitle("Удалить слой",{exact:true}).click();
 await expect(page.locator(".states-key")).toHaveCount(0);
 await expect.poll(async()=>(await shot()).equals(before)).toBe(true);
});

test("Delete in object tree removes objects even with mesh tool active",async({page})=>{
 await open(page,project());await page.locator(".tree-row").first().click();await page.keyboard.press("Delete");
 await expect(page.locator(".tree-row")).toHaveCount(0);
 await undo(page);await expect(page.locator(".tree-row")).toHaveCount(1);
});
test("transform scales base and edits Ctrl zone separately with one undo",async({page})=>{
 const preset=project();await open(page,preset);await page.keyboard.press("KeyG");
 await page.getByTitle("Вписать сцену",{exact:true}).click();
 const canvas=page.locator(".scene-viewport canvas").first(),box=(await canvas.boundingBox())!,z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2));
 const x=box.x+(box.width-400*z)/2+260*z,y=box.y+(box.height-300*z)/2+200*z;
 await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x+25*z,y+15*z,{steps:4});await page.mouse.up();
 await expect.poll(async()=>(await stored(page)).objects[0].base.sizeX).toBeGreaterThan(1);
 expect((await stored(page)).objects[0].artMesh).toEqual(preset.objects[0].artMesh);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].base).toEqual(preset.objects[0].base);
 await page.keyboard.down("Control");await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x+25*z,y+15*z,{steps:4});await page.mouse.up();await page.keyboard.up("Control");
 await expect.poll(async()=>(await stored(page)).objects[0].transformFrame?.a??160).toBeGreaterThan(160);
 expect((await stored(page)).objects[0].base).toEqual(preset.objects[0].base);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].transformFrame).toBeUndefined();
});

test("base transform records scale in selected state key without changing mesh",async({page})=>{
 const preset=project(),object=preset.objects[0],layer=makeLayer(0,"test");layer.poses=[{at:0,pose:{}}];object.script=writeStates(object.script,{layers:[layer]},object).script;
 await open(page,preset);await page.getByRole("tab",{name:/^Состояния/}).click();await expect(page.locator(".states-key")).toHaveCount(1);
 await page.keyboard.press("KeyG");await page.getByTitle("Вписать сцену",{exact:true}).click();
 const canvas=page.locator(".scene-viewport canvas").first(),box=(await canvas.boundingBox())!,z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2));
 const x=box.x+(box.width-400*z)/2+260*z,y=box.y+(box.height-300*z)/2+200*z;
 await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x+25*z,y+15*z,{steps:5});await page.mouse.up();
 await expect.poll(async()=>readStates((await stored(page)).objects[0].script).layers[0].poses[0].pose.sizeX??1).toBeGreaterThan(1);
 await expect.poll(async()=>(await stored(page)).objects[0].base).toEqual(object.base);
 expect((await stored(page)).objects[0].artMesh).toEqual(object.artMesh);
 await undo(page);await expect.poll(async()=>readStates((await stored(page)).objects[0].script).layers[0].poses[0].pose.sizeX??1).toBe(1);
});

test("tree Ctrl+D duplicates selection and Ctrl+A Delete removes it in one step",async({page})=>{
 await open(page,project());await page.locator(".tree-row").first().click();
 await page.keyboard.press("Control+d");await expect(page.locator(".tree-row")).toHaveCount(2);
 await expect(page.locator(".tree-row.selected")).toHaveCount(1);
 await page.keyboard.press("Control+z");await expect(page.locator(".tree-row")).toHaveCount(1);
 await page.keyboard.press("Control+Shift+z");await expect(page.locator(".tree-row")).toHaveCount(2);
 await page.keyboard.press("Control+a");await expect(page.locator(".tree-row.selected")).toHaveCount(2);
 await page.keyboard.press("Delete");await expect(page.locator(".tree-row")).toHaveCount(0);
 await page.keyboard.press("Control+z");await expect(page.locator(".tree-row")).toHaveCount(2);
});
test("tree navigation rename reorder and shortcut isolation",async({page})=>{
 const preset=project();preset.objects.push({...structuredClone(preset.objects[0]),id:"second",name:"Второй"});
 await open(page,preset);await page.locator(".tree-row").first().click();
 await page.keyboard.press("End");await expect(page.locator(".tree-row.selected")).toContainText("Второй");
 await page.keyboard.press("Shift+Home");await expect(page.locator(".tree-row.selected")).toHaveCount(2);
 await page.keyboard.press("Home");await page.keyboard.press("F2");
 const input=page.locator(".tree-row input");await expect(input).toBeFocused();
 await page.keyboard.press("Control+d");await expect(page.locator(".tree-row")).toHaveCount(2);
 await input.fill("Новое имя");await page.keyboard.press("Enter");
 await expect(page.locator(".tree-row").first()).toContainText("Новое имя");
 await page.keyboard.press("Control+d");await expect(page.locator(".tree-row")).toHaveCount(3);
 await page.keyboard.press("Control+z");await expect(page.locator(".tree-row")).toHaveCount(2);
 await page.locator(".tree-row").first().click();await page.keyboard.press("Alt+ArrowDown");
 await expect(page.locator(".tree-row").last()).toContainText("Новое имя");
 await page.locator(".scene-title").click();await page.keyboard.press("Control+d");await expect(page.locator(".tree-row")).toHaveCount(2);
});
test("tree arrows expand and collapse hierarchy and Ctrl+D copies a subtree",async({page})=>{
 const preset=project();preset.objects.push({...structuredClone(preset.objects[0]),id:"child",name:"Ребёнок",parentId:"surface"});
 await open(page,preset);await page.locator(".tree-row").first().click();
 await page.keyboard.press("ArrowLeft");await expect(page.locator(".tree-row")).toHaveCount(1);
 await page.keyboard.press("ArrowRight");await expect(page.locator(".tree-row")).toHaveCount(2);
 await page.keyboard.press("ArrowRight");await expect(page.locator(".tree-row.selected")).toContainText("Ребёнок");
 await page.keyboard.press("ArrowLeft");await expect(page.locator(".tree-row.selected")).toContainText("Проверка артмеша");
 await page.keyboard.press("Control+d");await expect(page.locator(".tree-row")).toHaveCount(4);
 await expect.poll(async()=>(await stored(page)).objects.length).toBe(4);
 const objects=(await stored(page)).objects,copy=objects.find(o=>o.id!=="surface"&&o.id!=="child"&&!o.parentId);
 expect(objects.filter(o=>o.parentId===copy.id)).toHaveLength(1);
 await page.keyboard.press("Control+z");await expect(page.locator(".tree-row")).toHaveCount(2);
});

test("visibility factors appear immediately and persist their selected variable",async({page})=>{
 const preset=project();preset.modules=[{name:"mic",type:"loudness",enabled:true,source:"live",config:{}}];
 await open(page,preset);await page.getByRole("tab",{name:/^Поведение/}).click();
 const section=page.locator(".visibility-section");await expect(section.getByText("Множителей нет",{exact:true})).toBeVisible();
 await page.getByLabel("Добавить множитель видимости").click();const source=page.getByRole("combobox",{name:"Множитель видимости",exact:true});
 await expect(source).toBeVisible();await expect(source).toHaveValue("");await source.fill("mic.level");await source.press("Enter");
 await expect.poll(async()=>{const {readBehaviour}=await import("../../src/engine/behaviour");return readBehaviour((await stored(page)).objects[0].script).visibility.length;}).toBe(1);
 await page.reload();await page.getByRole("tab",{name:/^Поведение/}).click();await expect(source).toHaveValue("mic.level");
 await section.getByTitle("Убрать источник",{exact:true}).click();await expect(section.getByText("Множителей нет",{exact:true})).toBeVisible();
 await expect.poll(async()=>{const {readBehaviour}=await import("../../src/engine/behaviour");return readBehaviour((await stored(page)).objects[0].script).visibility.length;}).toBe(0);
 await page.reload();await page.getByRole("tab",{name:/^Поведение/}).click();await expect(page.locator(".visibility-empty")).toBeVisible();
});

test("state angle preview rotates child position as well as its mesh orientation",async({page})=>{
 const {childScript}=await import("../../src/data/demoPreset");
 const preset=project(),parent=preset.objects[0],layer=makeLayer(0,"test");
 layer.poses=[{at:0,pose:{rotation:90}}];parent.script=writeStates(parent.script,{layers:[layer]},parent).script;
 preset.objects.push({...structuredClone(parent),id:"child",name:"Ребёнок",parentId:parent.id,script:childScript(),base:{...parent.base,x:200,y:80},width:50,height:40,artMesh:generateRegularArt(2,2,50,40)});
 await open(page,preset);await page.getByRole("tab",{name:/^Состояния/}).click();await expect(page.locator(".states-key")).toHaveCount(1);
 await page.mouse.move(0,0);
 const canvas=page.locator(".scene-viewport canvas").first(),box=(await canvas.boundingBox())!;
 const clip={...box,height:Math.min(450,box.height)};
 const expected=structuredClone(preset);expected.objects[0].script=rootScript();expected.objects[0].base.rotation=90;
 expected.objects[1].script=rootScript();expected.objects[1].base={...expected.objects[1].base,x:100,y:180,rotation:90};
 const reference=await page.context().newPage();
 try{
  await open(reference,expected);await reference.mouse.move(0,0);
  const refCanvas=reference.locator(".scene-viewport canvas").first(),refBox=(await refCanvas.boundingBox())!;
  const referenceImage=await reference.screenshot({clip:{...refBox,height:Math.min(450,refBox.height)}});
  await expect.poll(async()=>(await page.screenshot({clip})).equals(referenceImage)).toBe(true);
 }finally{await reference.close();}
});

test("editor and read-only overlay draw inherited child layer below its zero-layer neighbor",async({page})=>{
 const {childScript}=await import("../../src/data/demoPreset");
 const preset=project(false),base=preset.objects[0];preset.overlay.scaleMode="contain";
 preset.objects=[
  {...structuredClone(base),id:"parent",kind:"group",base:{...base.base,layer:-1},script:rootScript({layer:"-1"})},
  {...structuredClone(base),id:"child",parentId:"parent",script:childScript(),shape:{...base.shape!,fill:"#ff0000"}},
  {...structuredClone(base),id:"neighbor",script:rootScript(),shape:{...base.shape!,fill:"#0000ff"}},
 ];
 await open(page,preset);await page.locator(".scene-title").click();await page.keyboard.press("Shift+KeyK");
 const pixel=async(target:Page,overlay:boolean)=>target.locator(overlay?".overlay-canvas":".scene-viewport canvas").first().evaluate((canvas:HTMLCanvasElement,isOverlay)=>{
  const w=canvas.clientWidth,h=canvas.clientHeight,z=isOverlay?Math.min(w/400,h/300):Math.max(.05,Math.min((w-70)/400,(h-70)/300,2));
  const x=(w-400*z)/2+160*z,y=(h-300*z)/2+120*z;
  return Array.from(canvas.getContext("2d")!.getImageData(Math.floor(x*canvas.width/w),Math.floor(y*canvas.height/h),1,1).data);
 },overlay);
 await expect.poll(()=>pixel(page,false)).toEqual([0,0,255,255]);
 const overlay=await page.context().newPage();
 try{await overlay.goto("/overlay.html?overlay=1");await expect.poll(()=>pixel(overlay,true)).toEqual([0,0,255,255]);}
 finally{await overlay.close();}
});

test("dynamic brush redraws its footprint during a captured stroke",async({page})=>{
 await open(page,project());await page.keyboard.press("KeyB");
 const brush=page.getByRole("button",{name:"Кисть артмеша",exact:true});await brush.hover();
 await page.getByLabel("Радиус кисти артмеша").fill("25");await page.getByLabel("Режим кисти артмеша").selectOption("dynamic");
 const canvas=page.locator(".scene-viewport canvas").first(),box=(await canvas.boundingBox())!;
 const z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2));
 const x=box.x+(box.width-400*z)/2+100*z,y=box.y+(box.height-300*z)/2+80*z;
 await canvas.evaluate((el:HTMLCanvasElement)=>{
  const ctx=el.getContext("2d")!,arc=ctx.arc.bind(ctx);
  (el as any).__brushCircle=null;
  ctx.arc=(...args:Parameters<CanvasRenderingContext2D["arc"]>)=>{
   if(args[2]===25&&(ctx.strokeStyle as string)==="#b3e5db")(el as any).__brushCircle={x:args[0],y:args[1]};
   return arc(...args);
  };
 });
 await page.locator(".scene-title").hover();await page.mouse.move(x,y);await page.mouse.down();
 try{
  await page.mouse.move(x+70*z,y+20*z,{steps:8});
  await expect.poll(()=>canvas.evaluate(el=>{const p=(el as any).__brushCircle;return p?Math.hypot(p.x-170,p.y-100):Infinity;})).toBeLessThan(1);
 }finally{await page.mouse.up();}
});

test("tool settings are mutually exclusive even while the other tool retains focus",async({page})=>{
 await open(page,project());
 const mirror=page.getByRole("button",{name:"Симметрия артмеша",exact:true}),brush=page.getByRole("button",{name:"Кисть артмеша",exact:true});
 const mirrorOptions=page.getByRole("group",{name:"Настройки: Симметрия артмеша",exact:true}),brushOptions=page.getByRole("group",{name:"Настройки: Кисть артмеша",exact:true});
 await mirror.click();await expect(mirrorOptions).toBeVisible();
 await brush.hover();await expect(brushOptions).toBeVisible();await expect(mirrorOptions).toBeHidden();
 await brush.click();await mirror.hover();await expect(mirrorOptions).toBeVisible();await expect(brushOptions).toBeHidden();
 await page.locator(".scene-title").hover();await expect(mirrorOptions).toBeHidden();
});

test('deleting all vertices restores the full image, and mesh toolbar sits above the canvas',async({page})=>{
 await open(page,project());await page.keyboard.press('KeyR');
 const bar=page.getByRole('complementary',{name:'Редактор артмеша'}),canvas=page.locator('.scene-viewport canvas').first();
 const b=(await bar.boundingBox())!,c=(await canvas.boundingBox())!;expect(b.y+b.height).toBeLessThanOrEqual(c.y+1);
 await page.getByRole('button',{name:'Выделить всё',exact:true}).click();
 await page.getByRole('button',{name:'Удалить вершины',exact:true}).click();
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh??null).toBeNull();
 await expect.poll(()=>surfacePixel(page)).toEqual([255,255,255]);
});

test('brush and symmetry buttons are compact and pressure knots respond to drag and keyboard',async({page})=>{
 await open(page,project());
 const brush=page.getByRole('button',{name:'Кисть артмеша',exact:true}),symmetry=page.getByRole('button',{name:'Симметрия артмеша',exact:true});
 expect((await brush.boundingBox())!.width).toBeLessThanOrEqual(40);expect((await symmetry.boundingBox())!.width).toBeLessThanOrEqual(40);
 await brush.click();const curve=page.getByRole('slider',{name:'Усилие: точка 2'});
 await expect(curve).toBeVisible();await curve.press('ArrowDown');await expect(curve).toHaveAttribute('aria-valuenow','48');
 const p=(await curve.boundingBox())!;

 await page.mouse.move(p.x+p.width/2,p.y+p.height/2);await page.mouse.down();await page.mouse.move(p.x+p.width/2,p.y+20);await page.mouse.up();
 expect(Number(await curve.getAttribute('aria-valuenow'))).toBeLessThan(48);
 await page.getByRole('button',{name:'Сбросить',exact:true}).click();await expect(curve).toHaveAttribute('aria-valuenow','50');
});

test('mesh toolbar exposes generation directly without tabs and generator fits compact widths',async({page})=>{
 await open(page,project());
 const toolbar=page.getByRole('complementary',{name:'Редактор артмеша'});
 await expect(toolbar.getByRole('tab')).toHaveCount(0);
 await expect(toolbar.getByRole('button',{name:'Сгенерировать артмеш',exact:true})).toBeVisible();
 await toolbar.getByRole('button',{name:'Сгенерировать артмеш',exact:true}).click();
 const dialog=page.getByRole('dialog',{name:'Генерация артмеша'});
 for(const width of [1000,600,390]){
  await page.setViewportSize({width,height:820});
  await expect.poll(()=>dialog.evaluate(el=>el.scrollWidth<=el.clientWidth+1)).toBe(true);
  const b=(await dialog.boundingBox())!;expect(b.x).toBeGreaterThanOrEqual(0);expect(b.x+b.width).toBeLessThanOrEqual(width+1);
  await expect(dialog.getByRole('button',{name:'Заменить сетку',exact:true})).toBeVisible();
 }
});

async function artToolScreen(page:Page){
 await page.getByTitle('Вписать сцену',{exact:true}).click();
 const canvas=page.locator('.scene-viewport canvas').first(),box=(await canvas.boundingBox())!;
 const z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2));
 return {canvas,z,point:(x:number,y:number)=>({x:box.x+(box.width-400*z)/2+(100+x)*z,y:box.y+(box.height-300*z)/2+(80+y)*z})};
}

test('symmetry axis works without a mesh, binds to pivot, drags and creates paired points',async({page})=>{
 await open(page,project(false));await page.keyboard.press('KeyR');
 const symmetry=page.getByRole('button',{name:'Симметрия артмеша',exact:true});await symmetry.click();await symmetry.hover();
 await page.getByLabel('Привязка оси симметрии',{exact:true}).selectOption('pivot');
 const {point,canvas}=await artToolScreen(page);
 const a=point(0,0),b=point(30,50);
 await page.mouse.move(a.x,a.y);await page.mouse.down();await page.mouse.move(b.x,b.y,{steps:5});await page.mouse.up();
 await symmetry.hover();await expect(page.getByLabel('Привязка оси симметрии',{exact:true})).toHaveValue('manual');
 const p=point(10,10);await page.mouse.click(p.x,p.y);
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh?.vertices.length).toBe(2);
 const vertices=(await stored(page)).objects[0].artMesh.vertices;
 expect(vertices[0].rest.x).toBeCloseTo(10,0);expect(vertices[1].rest.x).toBeCloseTo(50,0);
 expect(vertices[0].rest.y).toBeCloseTo(vertices[1].rest.y);
 // Axis remains a tool setting, not physical geometry or a base transform.
 expect((await stored(page)).objects[0].base).toEqual(project(false).objects[0].base);
 await canvas.focus();
});

test('one clipboard places multiple floating point fragments and Escape leaves placed copies intact',async({page})=>{
 await open(page,project());await page.keyboard.press('KeyR');
 const {point,canvas}=await artToolScreen(page);
 await page.getByRole('button',{name:'Выделить всё',exact:true}).click();await canvas.focus();
 await page.keyboard.press('Control+c');await page.keyboard.press('Control+v');
 for(const [x,y] of [[210,40],[210,150]]){const p=point(x,y);await page.mouse.move(p.x,p.y);await page.mouse.click(p.x,p.y);}
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.vertices.length).toBe(12);
 await page.keyboard.press('Escape');
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.vertices.length).toBe(12);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artMesh.vertices.length).toBe(8);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artMesh.vertices.length).toBe(4);
});

test('point frame in transform mode scales selected points without editing object base or topology',async({page})=>{
 const preset=project();await open(page,preset);
 await page.getByRole('button',{name:'Выделить всё',exact:true}).click();
 await page.getByTitle('Базовый трансформ (G) · Ctrl — рамка · Alt — пивот · Shift — пропорции / центр',{exact:true}).click();
 await page.getByRole('button',{name:'Цель трансформации',exact:true}).click();
 const {point,canvas}=await artToolScreen(page);await canvas.focus();await page.keyboard.press('KeyM');
 const from=point(-10,-10),to=point(170,130);await page.mouse.move(from.x,from.y);await page.mouse.down();await page.mouse.move(to.x,to.y);await page.mouse.up();await page.keyboard.press('KeyV');
 await expect(page.getByRole('button',{name:'Цель трансформации',exact:true})).toHaveText('Точки');
 const a=point(160,120),b=point(180,140);
 await page.mouse.move(a.x,a.y);await page.mouse.down();await page.mouse.move(b.x,b.y,{steps:5});await page.mouse.up();
 await expect.poll(async()=>Object.keys((await stored(page)).objects[0].artPose??{}).length).toBe(4);
 const object=(await stored(page)).objects[0];expect(object.base).toEqual(preset.objects[0].base);expect(object.artMesh).toEqual(preset.objects[0].artMesh);
 expect(object.artPose.v3.x).toBeGreaterThan(10);expect(object.artPose.v3.y).toBeGreaterThan(10);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artPose).toEqual({});
});

test('right click on symmetry axis mirrors the selected subgraph with one undo',async({page})=>{
 const preset=project(false);let o=preset.objects[0];
 for(const p of [{x:80,y:0},{x:20,y:60},{x:80,y:120}])o=editArtTopology(o,{type:'create',point:p,connect:true});preset.objects[0]=o;
 await open(page,preset);await page.keyboard.press('KeyR');
 await page.getByRole('button',{name:'Выделить всё',exact:true}).click();
 await page.getByRole('button',{name:'Симметрия артмеша',exact:true}).click();
 const {point}=await artToolScreen(page),axis=point(80,30);
 await page.mouse.click(axis.x,axis.y,{button:'right'});
 await page.getByRole('menuitem',{name:'Зеркально скопировать выделенное',exact:true}).click();
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh.vertices.length).toBe(4);
 const m=(await stored(page)).objects[0].artMesh;expect(m.triangles).toHaveLength(2);expect(m.vertices[3].rest.x).toBeCloseTo(140);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artMesh.vertices.length).toBe(3);
});

test('cut uses the shared clipboard; right click ends repeated placement and undo restores the source',async({page})=>{
 const preset=project();await open(page,preset);await page.keyboard.press('KeyR');
 const {point,canvas}=await artToolScreen(page);
 await page.getByRole('button',{name:'Выделить всё',exact:true}).click();await canvas.focus();
 await page.keyboard.press('Control+x');await expect.poll(async()=>(await stored(page)).objects[0].artMesh??null).toBeNull();
 await page.keyboard.press('Control+v');const p=point(200,150);await page.mouse.move(p.x,p.y);await page.mouse.click(p.x,p.y);
 await expect.poll(async()=>(await stored(page)).objects[0].artMesh?.vertices.length).toBe(4);
 await page.mouse.click(p.x,p.y,{button:'right'});await expect(page.getByRole('menuitem')).toHaveCount(0);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artMesh??null).toBeNull();
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artMesh).toEqual(preset.objects[0].artMesh);
});

test('States copies hand preview ownership over explicitly while Scene interaction retains the key context',async({page})=>{
 const preset=project(),object=preset.objects[0],a=makeLayer(0,'test'),b=makeLayer(1,'test');a.poses=[{at:0,pose:{x:45}}];b.poses=[{at:0,pose:{x:-45}}];object.script=writeStates(object.script,{layers:[a,b]},object).script;
 await open(page,preset);await page.getByRole('tab',{name:/^Состояния/}).click();
 await tabAction(page,'Копия: Состояния');const popup=page.waitForEvent('popup');await tabAction(page,'Отделить: Состояния','last');const child=await popup;await expect(child.locator('.states-layer')).toHaveCount(2);
 await page.bringToFront();await page.getByRole('tab',{name:/^Состояния/}).click();await page.locator('.states-layer').first().click();await page.mouse.move(0,0);
 const canvas=page.locator('.scene-viewport canvas').first(),box=(await canvas.boundingBox())!,shot=()=>page.screenshot({clip:{...box,height:Math.min(box.height,450)}});const first=await shot();
 await child.locator('.states-layer').nth(1).click();await expect.poll(async()=>(await shot()).equals(first)).toBe(false);await page.bringToFront();await page.locator('.scene-title').click({position:{x:5,y:5}});await page.mouse.move(0,0);const second=await shot();
 await expect.poll(async()=>(await shot()).equals(second)).toBe(true);
 await page.locator('.states-layer').first().click();await page.mouse.move(0,0);await expect.poll(async()=>(await shot()).equals(first)).toBe(true);
 await child.getByRole('button',{name:'Вернуть в редактор',exact:true}).click();
});

test('selected object appears in Objects heading and whole mesh and selected fragment copying remain distinct',async({page})=>{
 await open(page,project());await expect(page.getByLabel('Выбранный объект',{exact:true})).toHaveText('Проверка артмеша');
 const toolbar=page.getByLabel('Редактор артмеша',{exact:true});await expect(toolbar.locator('.artmesh-toolbar-title')).toHaveText('Артмеш');
 await meshMenu(page,'Копировать артмеш');
 const clip=()=>page.evaluate(()=>JSON.parse(localStorage.getItem('yappytuberplus.artmesh.clip.v1')!));expect((await clip()).mesh.vertices).toHaveLength(4);
 await page.keyboard.press('KeyR');await page.getByTitle('Вписать сцену',{exact:true}).click();
 const box=(await page.locator('.scene-viewport canvas').first().boundingBox())!,z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2));
 await page.mouse.click(box.x+(box.width-400*z)/2+100*z,box.y+(box.height-300*z)/2+80*z);
 await meshMenu(page,'Копировать точки');expect((await clip()).mesh.vertices).toHaveLength(1);expect((await clip()).mesh.triangles).toHaveLength(0);
});

test('dedicated edge tool chains vertices without modifying point selection and Escape returns to editing',async({page})=>{
 await open(page,project());await page.keyboard.press('KeyR');await page.getByTitle('Вписать сцену',{exact:true}).click();
 const box=(await page.locator('.scene-viewport canvas').first().boundingBox())!;
 const z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2));
 const click=async(x:number,y:number)=>page.mouse.click(box.x+(box.width-400*z)/2+(100+x)*z,box.y+(box.height-300*z)/2+(80+y)*z);
 await click(160,120);const tool=page.getByRole('button',{name:'Ручные рёбра',exact:true});await expect(tool.locator('svg circle')).toHaveCount(2);await tool.click();await expect(tool).toHaveAttribute('aria-pressed','true');await expect(tool).toHaveClass(/active/);await expect(tool).toHaveAttribute('title',/Ручные рёбра/);await expect(page.locator('.scene-tools > button').first()).not.toHaveClass(/active/);
 await page.keyboard.down("Control");await click(160,0);await click(0,120);await click(0,0);await page.keyboard.up("Control");
 const mesh=async()=>(await stored(page)).objects[0].artMesh;
 await expect.poll(async()=>(await mesh()).manualEdges).toEqual([['v1','v2'],['v2','v0']]);
 await click(70,60);await expect.poll(async()=>(await mesh()).vertices.length).toBe(4);
 await page.keyboard.press('Escape');await expect(tool).toHaveAttribute('aria-pressed','false');
 await page.keyboard.press('Delete');await expect.poll(async()=>(await mesh()).vertices.map((v:any)=>v.id)).toEqual(['v0','v1','v2']);
 await undo(page);await expect.poll(async()=>(await mesh()).vertices.length).toBe(4);
});

test('scene shortcut guide contains mesh workflow help instead of expanding the mesh toolbar',async({page})=>{
 await open(page,project());await page.getByRole('button',{name:'Клавиши и сочетания',exact:true}).click();
 const guide=page.getByRole('dialog',{name:'Параметры приложения'});await expect(guide.getByRole('tab',{name:'Горячие клавиши',exact:true})).toHaveAttribute('aria-selected','true');
 await expect(guide).toContainText('Ручные рёбра');await expect(guide).toContainText('Ручные рёбра сохраняют приоритет');await expect(guide).toContainText('ПКМ или Esc завершает вставку');
 await guide.getByRole('button',{name:'Закрыть параметры',exact:true}).click();await expect(guide).toHaveCount(0);
 const toolbar=page.getByLabel('Редактор артмеша',{exact:true});await expect(toolbar.getByRole('button',{name:'Копировать ▾',exact:true})).toBeVisible();await expect(toolbar.getByRole('button',{name:'Вставить ▾',exact:true})).toBeVisible();
});

test('brush settings remain visible over scene interaction and show pressure values',async({page})=>{
 await open(page,project());const brush=page.getByRole('button',{name:'Кисть артмеша',exact:true});await brush.click();
 const settings=page.getByRole('group',{name:'Настройки: Кисть артмеша'});await expect(settings).toBeVisible();await expect(settings.getByLabel('Текущий нажим пера')).toContainText('Нажим:');
 const canvas=page.locator('.scene-viewport canvas').first(),box=(await canvas.boundingBox())!;await page.mouse.click(box.x+box.width/2,box.y+box.height/2);await expect(settings).toBeVisible();await brush.click();await expect(settings).toBeHidden();
});

test('stationary pen pressure updates the pinned brush readout without dragging vertices',async({page})=>{
 const preset=project();await open(page,preset);await page.getByRole('button',{name:'Кисть артмеша',exact:true}).click();const readout=page.getByLabel('Текущий нажим пера');await expect(readout).toBeVisible();
 const canvas=page.locator('.scene-viewport canvas').first(),box=(await canvas.boundingBox())!,event={pointerType:'pen',pointerId:77,clientX:box.x+20,clientY:box.y+20,buttons:1};
 await canvas.dispatchEvent('pointermove',{...event,pressure:.2});await expect(readout).toContainText('Нажим: 20%');await canvas.evaluate((el,e)=>el.dispatchEvent(new PointerEvent('pointerrawupdate',{...e,pressure:.8,bubbles:true})),event);await expect(readout).toContainText('Нажим: 80%');expect((await stored(page)).objects[0].artMesh).toEqual(preset.objects[0].artMesh);
});

test('independent pen radius and hardness affect a static stroke without reversing prior movement',async({page})=>{
 const preset=project(false);preset.objects[0].shape!.items=[{id:'path',kind:'path',points:[{x:0,y:0},{x:160,y:0},{x:160,y:120},{x:0,y:120}],closed:true}];
 await open(page,preset);await page.getByTitle('Деформация артмеша (T)',{exact:true}).click();await page.keyboard.press('KeyB');await page.getByRole('button',{name:'Кисть артмеша',exact:true}).click();
 await expect(page.getByLabel('Нажим пера — сила кисти')).toBeChecked();await expect(page.getByLabel('Нажим пера — радиус кисти')).not.toBeChecked();await expect(page.getByLabel('Нажим пера — жёсткость кисти')).not.toBeChecked();
 await page.getByLabel('Нажим пера — радиус кисти').check();await page.getByLabel('Нажим пера — жёсткость кисти').check();await page.getByRole('button',{name:'Кисть артмеша',exact:true}).click();await page.getByTitle('Вписать сцену',{exact:true}).click();
 const before=(await stored(page)).objects[0].shape;const canvas=page.locator('.scene-viewport canvas').first(),box=(await canvas.boundingBox())!,z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2));
 const x=box.x+(box.width-400*z)/2+100*z,y=box.y+(box.height-300*z)/2+80*z;
 await page.mouse.move(x,y);await page.mouse.down();const move=async(dx:number,pressure:number)=>canvas.dispatchEvent('pointermove',{pointerId:1,pointerType:'pen',buttons:1,clientX:x+dx*z,clientY:y,pressure});
 await move(10,1);await move(20,0);await move(30,1);await page.mouse.up();
 await expect.poll(async()=>(await stored(page)).objects[0].shape.items[0].points[0].x).toBeCloseTo(20,1);
 await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].shape.items[0].points).toEqual(before.items[0].points);
});

test('pressure test area displays pen input without editing the project',async({page})=>{
 const preset=project();await open(page,preset);await page.getByRole('button',{name:'Кисть артмеша',exact:true}).click();const area=page.getByRole('region',{name:'Область проверки нажима пера'}),out=page.getByLabel('Нажим в тестовой области');await expect(out).toHaveText('Нет сигнала пера');
 const before=(await stored(page)).objects;await area.dispatchEvent('pointerdown',{pointerType:'pen',pointerId:88,pressure:.2,buttons:1});await expect(out).toContainText('Нажим 20%');await area.evaluate(el=>el.dispatchEvent(new PointerEvent('pointerrawupdate',{pointerType:'pen',pointerId:88,pressure:.8,buttons:1,bubbles:true}))); await expect(out).toContainText('Нажим 80%');await area.dispatchEvent('pointerup',{pointerType:'pen',pointerId:88});await expect(out).toHaveText('Нет сигнала пера');expect((await stored(page)).objects).toEqual(before);
});

test('dynamic symmetric brush keeps topology and undoes mirrored pen stroke once',async({page})=>{
 const preset=project();await open(page,preset);await page.keyboard.press('KeyB');const brush=page.getByRole('button',{name:'Кисть артмеша',exact:true});await brush.click();await page.getByLabel('Режим кисти артмеша').selectOption('dynamic');await page.getByLabel('Нажим пера — радиус кисти').check();await page.getByLabel('Нажим пера — жёсткость кисти').check();await brush.click();await page.getByRole('button',{name:'Симметрия артмеша',exact:true}).click();await page.getByTitle('Вписать сцену',{exact:true}).click();
 const canvas=page.locator('.scene-viewport canvas').first(),box=(await canvas.boundingBox())!,z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2)),x=box.x+(box.width-400*z)/2+100*z,y=box.y+(box.height-300*z)/2+80*z;
 await page.mouse.move(x,y);await page.mouse.down();await canvas.dispatchEvent('pointermove',{pointerId:1,pointerType:'pen',buttons:1,clientX:x+12*z,clientY:y+6*z,pressure:1});await page.mouse.up();await expect.poll(async()=>(await stored(page)).objects[0].artPose.v0?.x??0).toBeGreaterThan(0);const object=(await stored(page)).objects[0];expect(object.artPose.v1.x).toBeCloseTo(-object.artPose.v0.x,3);expect(object.artPose.v1.y).toBeCloseTo(object.artPose.v0.y,3);expect(object.artMesh).toEqual(preset.objects[0].artMesh);await undo(page);await expect.poll(async()=>(await stored(page)).objects[0].artPose).toEqual({});
});

test('crossing edge warning overlays the scene without moving the canvas',async({page})=>{
 await open(page,project());await page.keyboard.press('KeyR');await page.getByTitle('Вписать сцену',{exact:true}).click();
 const canvas=page.locator('.scene-viewport canvas').first(),box=(await canvas.boundingBox())!;
 const z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2));
 const click=async(x:number,y:number)=>page.mouse.click(box.x+(box.width-400*z)/2+(100+x)*z,box.y+(box.height-300*z)/2+(80+y)*z);
 await page.getByRole('button',{name:'Ручные рёбра',exact:true}).click();await click(0,0);await click(160,120);
 const before=(await canvas.boundingBox())!;await click(160,0);await click(0,120);
 const warning=page.locator('.scene-topology-warning');await expect(warning).toContainText(/пересекаются/i);const after=(await canvas.boundingBox())!;
 expect(after).toEqual(before);await warning.getByRole('button',{name:'Закрыть предупреждение'}).click();await expect(warning).toHaveCount(0);expect(await canvas.boundingBox()).toEqual(before);
});

test('pen temporarily replaces manual brush strength and hardness without changing sliders',async({page})=>{
 await open(page,project());await page.getByRole('button',{name:'Кисть артмеша',exact:true}).click();
 const strength=page.getByLabel('Сила кисти артмеша'),hardness=page.getByLabel('Жёсткость кисти артмеша'),readout=page.getByLabel('Текущий нажим пера');
 await strength.fill('0.3');await hardness.fill('0.8');await page.getByLabel('Нажим пера — жёсткость кисти').check();
 const canvas=page.locator('.scene-viewport canvas').first(),box=(await canvas.boundingBox())!,event={pointerType:'pen',pointerId:77,clientX:box.x+20,clientY:box.y+20,buttons:1};
 await canvas.dispatchEvent('pointermove',{...event,pressure:.25});await expect(readout).toContainText('сила: 25%');await expect(readout).toContainText('жёсткость: 25%');await expect(strength).toHaveValue('0.3');await expect(hardness).toHaveValue('0.8');
 await page.getByLabel('Нажим пера — сила кисти').uncheck();await page.getByLabel('Нажим пера — жёсткость кисти').uncheck();await expect(readout).toContainText('сила: 30%');await expect(readout).toContainText('жёсткость: 80%');
});

test('switching from full pen pressure to mouse restores manual brush settings',async({page})=>{
 await open(page,project());await page.getByRole('button',{name:'Кисть артмеша',exact:true}).click();await page.getByLabel('Сила кисти артмеша').fill('0.3');await page.getByLabel('Жёсткость кисти артмеша').fill('0.8');await page.getByLabel('Нажим пера — жёсткость кисти').check();
 const canvas=page.locator('.scene-viewport canvas').first(),box=(await canvas.boundingBox())!,readout=page.getByLabel('Текущий нажим пера');
 await canvas.dispatchEvent('pointermove',{pointerType:'pen',pointerId:77,clientX:box.x+20,clientY:box.y+20,buttons:1,pressure:1});await expect(readout).toContainText('сила: 100%');
 await canvas.dispatchEvent('pointermove',{pointerType:'mouse',pointerId:1,clientX:box.x+21,clientY:box.y+20,buttons:0,pressure:0});await expect(readout).toContainText('нет сигнала пера');await expect(readout).toContainText('сила: 30%');await expect(readout).toContainText('жёсткость: 80%');
});

test('manual strength and pen override affect the actual static brush stroke',async({page})=>{
 const preset=project(false);preset.objects[0].shape!.items=[{id:'path',kind:'path',points:[{x:0,y:0},{x:160,y:0},{x:160,y:120},{x:0,y:120}],closed:true}];
 await open(page,preset);await page.keyboard.press('KeyB');const brush=page.getByRole('button',{name:'Кисть артмеша',exact:true});await brush.click();await page.getByLabel('Сила кисти артмеша').fill('0.3');await page.getByLabel('Нажим пера — сила кисти').uncheck();await brush.click();await page.getByTitle('Вписать сцену',{exact:true}).click();
 const canvas=page.locator('.scene-viewport canvas').first(),box=(await canvas.boundingBox())!,z=Math.max(.05,Math.min((box.width-70)/400,(box.height-70)/300,2)),x=box.x+(box.width-400*z)/2+100*z,y=box.y+(box.height-300*z)/2+80*z;
 await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x+20*z,y,{steps:4});await page.mouse.up();
 const value=async()=>(await stored(page)).objects[0].shape.items[0].points[0].x;await expect.poll(value).toBeCloseTo(6,1);await undo(page);await expect.poll(value).toBeCloseTo(0,1);
 await brush.click();await page.getByLabel('Нажим пера — сила кисти').check();await brush.click();await page.mouse.move(x,y);await page.mouse.down();await canvas.dispatchEvent('pointermove',{pointerId:1,pointerType:'pen',buttons:1,clientX:x+20*z,clientY:y,pressure:.5});await page.mouse.up();await expect.poll(value).toBeCloseTo(10,1);await undo(page);await expect.poll(value).toBeCloseTo(0,1);
});
