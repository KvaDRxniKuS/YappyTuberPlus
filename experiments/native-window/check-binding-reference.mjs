// Regenerate/check the narrow binding golden cases using the actual WebView
// compiler. Requires TypeScript 5.8.3 available to Node (e.g. NODE_PATH).
// This transpiles only these local, trusted repo modules and does not evaluate
// project files. No application or saved project data is changed.
import {createRequire} from 'node:module';
import {readFile,writeFile,mkdir,rm} from 'node:fs/promises';
import {pathToFileURL} from 'node:url';
import path from 'node:path';
const require=createRequire(import.meta.url),ts=require('typescript');
if(ts.version!=='5.8.3')throw new Error(`expected TypeScript 5.8.3, got ${ts.version}`);
const root=process.cwd(),temp=path.join(root,'.cache','binding-reference-js');
const target=path.join(root,'experiments/native-window/rig-demo/tests/fixtures/base_binding_reference.json');
await mkdir(temp,{recursive:true});
try {
  for(const name of ['scalarValue','scripts','baseBindings','parameterSearch','scriptNames','visibility','rename']) {
    const source=await readFile(path.join(root,'src/engine',`${name}.ts`),'utf8');
    const js=ts.transpileModule(source,{compilerOptions:{module:ts.ModuleKind.ESNext,target:ts.ScriptTarget.ES2022}}).outputText
      .replaceAll("'./scalarValue'","'./scalarValue.mjs'").replaceAll("'./scripts'","'./scripts.mjs'")
      .replaceAll('"./scripts"','"./scripts.mjs"').replaceAll('"./scriptNames"','"./scriptNames.mjs"').replaceAll('"./visibility"','"./visibility.mjs"');
    await writeFile(path.join(temp,`${name}.mjs`),js);
  }
  // Extract ParamPicker's actual local placement function from the TSX AST.
  // The synthetic input implements only getBoundingClientRect; no DOM, user
  // project or app code is evaluated. Geometry remains in CSS logical pixels.
  const pickerSource=await readFile(path.join(root,'src/components/ParamPicker.tsx'),'utf8');
  const pickerAst=ts.createSourceFile('ParamPicker.tsx',pickerSource,ts.ScriptTarget.Latest,true,ts.ScriptKind.TSX);
  let placeExpression;function findPlace(node){if(ts.isVariableDeclaration(node)&&node.name.getText(pickerAst)==='place'&&node.initializer&&ts.isArrowFunction(node.initializer))placeExpression=node.initializer.getText(pickerAst);ts.forEachChild(node,findPlace);}findPlace(pickerAst);
  if(!placeExpression)throw new Error('ParamPicker placement function not found');
  const place=new Function('input','innerWidth','innerHeight','setRect',`return (${placeExpression})();`);
  const popupCases=[
    {viewport:[800,600],anchor:{left:100,top:100,width:120,height:26}},
    {viewport:[800,600],anchor:{left:700,top:500,width:120,height:26}},
    {viewport:[800,600],anchor:{left:200,top:244,width:400,height:26}},
    {viewport:[800,600],anchor:{left:200,top:243,width:400,height:26}},
    {viewport:[400,240],anchor:{left:350,top:100,width:150,height:26}},
    {viewport:[100,120],anchor:{left:-50,top:80,width:60,height:26}},
    {viewport:[1200,800],anchor:{left:30,top:200,width:2000,height:26}},
    {viewport:[17,40],anchor:{left:1,top:5,width:2,height:26}},
  ];
  const popupText=popupCases.map(test=>{const r={...test.anchor,bottom:test.anchor.top+test.anchor.height};let placed=null;place({current:{getBoundingClientRect:()=>r}},...test.viewport,v=>{placed=v;});if(!placed)throw new Error('placement missing');return [...test.viewport,r.left,r.top,r.width,r.height,placed.left,placed.top,placed.width].join('\t');}).join('\n')+'\n';
  const popupTarget=path.join(root,'crates/native-ui-core/tests/fixtures/inspector_popup_reference.tsv');
  if(process.argv.includes('--check')){if((await readFile(popupTarget,'utf8')).replaceAll('\r\n','\n')!==popupText)throw new Error('ParamPicker popup reference differs');}else{await mkdir(path.dirname(popupTarget),{recursive:true});await writeFile(popupTarget,popupText);}
  // Execute the actual scroll callback with synthetic ancestors; do not load
  // React or any project. Each ancestor uses computed overflowY and bounds.
  let scrollExpression;function findScroll(node){if(ts.isVariableDeclaration(node)&&node.name.getText(pickerAst)==='scroll'&&node.initializer&&ts.isArrowFunction(node.initializer))scrollExpression=node.initializer.getText(pickerAst);ts.forEachChild(node,findScroll);}findScroll(pickerAst);
  if(!scrollExpression)throw new Error('ParamPicker scroll callback not found');
  const scrollJs=ts.transpileModule(`const callback=${scrollExpression};`,{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText;
  const runScroll=new Function('popup','input','getComputedStyle','setOpen','place','event',`${scrollJs} callback(event);`);
  const scrollCases=[
    [0,10,20,'auto',0,50,'visible',0,100], [0,0,10,'hidden',10,40,'visible',0,100],
    [0,40,50,'scroll',10,40,'visible',0,100], [0,9,11,'auto',10,40,'hidden',0,50],
    [0,20,30,'visible',100,200,'auto',0,20], [0,20,30,'clip',100,200,'visible',0,10],
    [1,0,10,'hidden',10,40,'hidden',50,60], [0,20,30,'overlay',100,200,'visible',0,10],
    [0,20,30,'visible',100,200,'hidden',29,40], [0,20,30,'scroll',0,100,'hidden',30,80],
  ];
  const scrollText=scrollCases.map(row=>{const [inside,top,bottom,style1,t1,b1,style2,t2,b2]=row;const ancestor2={style:style2,top:t2,bottom:b2,parentElement:null};const ancestor1={style:style1,top:t1,bottom:b1,parentElement:ancestor2};for(const a of [ancestor1,ancestor2])a.getBoundingClientRect=()=>a;let result='ignore';runScroll({current:{contains:()=>!!inside}},{current:{parentElement:ancestor1,getBoundingClientRect:()=>({top,bottom})}},a=>({overflowY:a.style}),()=>{result='close';},()=>{result='place';},{target:{}});return [...row,result].join('\t');}).join('\n')+'\n';
  const scrollTarget=path.join(root,'crates/native-ui-core/tests/fixtures/inspector_popup_scroll_reference.tsv');
  if(process.argv.includes('--check')){if((await readFile(scrollTarget,'utf8')).replaceAll('\r\n','\n')!==scrollText)throw new Error('ParamPicker scroll reference differs');}else{await writeFile(scrollTarget,scrollText);}
  // Compare native descendant transforms with the actual structure.ts
  // implementation. Extract only the two pure functions they require; the
  // synthetic fixtures below contain no user project data.
  const structureSource=await readFile(path.join(root,'src/engine/structure.ts'),'utf8');
  const structureAst=ts.createSourceFile('structure.ts',structureSource,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
  const functions=new Map();
  for(const node of structureAst.statements)if(ts.isFunctionDeclaration(node)&&node.name&&['subtreeBlock','propagateBase'].includes(node.name.text))functions.set(node.name.text,node.getText(structureAst).replace(/^export\s+/,''));
  if(functions.size!==2)throw new Error('structure propagation functions missing');
  const structureJs=ts.transpileModule([...functions.values()].join('\n')+'\nreturn propagateBase;', {compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText;
  const propagateBase=new Function(structureJs)();
  const base=(x,y,rotation=0,sizeX=1,sizeY=1)=>({x,y,rotation,sizeX,sizeY,skewX:0,skewY:0,opacity:1,visible:1,layer:0});
  const objects=[{id:'group',parentId:null,base:base(10,-5,15,2,-1)},
    {id:'child',parentId:'group',base:base(15,3,40,3,4)},
    {id:'grandchild',parentId:'child',base:base(-4,8,-30,0.5,-2)},
    {id:'other',parentId:null,base:base(7,9)}];
  const propagationCases=[['x',20],['y',-20],['rotation',105],['rotation',-25],['sizeX',-3],['sizeY',2],['sizeX',0]];
  const propagation=propagationCases.map(([field,value])=>{const before=objects[0].base;const after={...before,[field]:value};const expected=propagateBase(objects,'group',before,after).map(o=>o.id==='group'?{...o,base:after}:o);return {field,value,objects,expected};});
  const propagationText=JSON.stringify(propagation,null,2)+'\n';
  const propagationTarget=path.join(root,'experiments/native-window/rig-demo/tests/fixtures/inspector_propagation_reference.json');
  if(process.argv.includes('--check')){if((await readFile(propagationTarget,'utf8')).replaceAll('\r\n','\n')!==propagationText)throw new Error('inspector propagation reference differs');}else await writeFile(propagationTarget,propagationText);
  // History uses the actual WebView implementation and retained-size code.
  // assetIdOf is irrelevant here: none of these snapshots contains assets or
  // calls assetIds, so its import is replaced with an inert local stub.
  for (const name of ['retainedSize','history']) {
    const source=await readFile(path.join(root,'src/engine',`${name}.ts`),'utf8');
    const js=ts.transpileModule(source,{compilerOptions:{module:ts.ModuleKind.ESNext,target:ts.ScriptTarget.ES2022}}).outputText
      .replaceAll('"./retainedSize"','"./retainedSize.mjs"').replaceAll('"./assets"','"./history-assets-stub.mjs"');
    await writeFile(path.join(temp,`${name}.mjs`),js);
  }
  await writeFile(path.join(temp,'history-assets-stub.mjs'),'export function assetIdOf(){ return null; }\n');
  const {History}=await import(pathToFileURL(path.join(temp,'history.mjs')));
  const scenarios=[
    {name:'coalesce-and-selection',ops:[{edit:'a',field:'x',value:3,at:100},{select:'b'},{edit:'b',field:'y',value:4,at:799},{undo:800},{redo:801},{undo:802}]},
    {name:'boundary-and-redo-key',ops:[{edit:'a',field:'x',value:3,at:100},{edit:'a',field:'y',value:4,at:800},{undo:801},{redo:802},{edit:'b',field:'x',value:7,at:803},{undo:804},{undo:805},{redo:806}]},
    {name:'undo-branch-and-binding-key',ops:[{edit:'a',field:'x',value:2,at:1},{edit:'b',field:'x',value:3,at:2},{undo:3},{edit:'a',field:'y',value:4,at:4},{edit:'a',field:'x',value:'mouse.x',at:5},{edit:'b',field:'y',value:7,at:6},{undo:7},{undo:8},{undo:9}]},
  ];
  const historyText=JSON.stringify(scenarios.map(test=>{
    const history=new History();let objects={a:{x:0,y:0},b:{x:0,y:0}},selection=['a'];
    const snapshot=()=>({preset:{objects},selection:[...selection]});
    const result=[];
    for(const op of test.ops){
      if(op.select)selection=[op.select];
      else if(op.edit){history.record(snapshot(),'base',typeof op.value==='number'?'multi-base':undefined,op.at);objects={...objects,[op.edit]:{...objects[op.edit],[op.field]:op.value}};}
      else {const restored=op.undo!==undefined?history.undo(snapshot(),op.undo):history.redo(snapshot(),op.redo);if(restored){objects=restored.preset.objects;selection=restored.selection;}}
      result.push({objects,selection,undo:history.canUndo,redo:history.canRedo,depth:history.depth});
    }
    return {...test,result};
  }),null,2)+'\n';
  const historyTarget=path.join(root,'experiments/native-window/rig-demo/tests/fixtures/inspector_history_reference.json');
  if(process.argv.includes('--check')){if((await readFile(historyTarget,'utf8')).replaceAll('\r\n','\n')!==historyText)throw new Error('inspector history reference differs');}else await writeFile(historyTarget,historyText);
  // Exercise the actual WebView mouse and external mapping helpers, with the
  // checked-in module definitions. No network or project files are used.
  for(const name of ['tracker','external','pointer','pulse','viseme','manual','autoblink','physics']) {
    const source=await readFile(path.join(root,'src/modules',`${name}.ts`),'utf8');
    const js=ts.transpileModule(source,{compilerOptions:{module:ts.ModuleKind.ESNext,target:ts.ScriptTarget.ES2022}}).outputText.replaceAll('"./tracker"','"./tracker.mjs"').replaceAll('"../engine/scalarValue"','"./scalarValue.mjs"');
    await writeFile(path.join(temp,`${name}.mjs`),js);
  }
  const {externalInputs}=await import(pathToFileURL(path.join(temp,'external.mjs')));
  const {mouseButtons,mouseButtonLabel}=await import(pathToFileURL(path.join(temp,'pointer.mjs')));
  const {pulseInputs}=await import(pathToFileURL(path.join(temp,'pulse.mjs')));
  const {visemeInputs}=await import(pathToFileURL(path.join(temp,'viseme.mjs')));
  const {enumInputs,manualMode}=await import(pathToFileURL(path.join(temp,'manual.mjs')));
  const {autoBlinkInputs}=await import(pathToFileURL(path.join(temp,'autoblink.mjs')));
  const {physicsInputs}=await import(pathToFileURL(path.join(temp,'physics.mjs')));
  const definitions={};for(const kind of ['mouse','twitch','external','vtuberstudio','ifacialmocap','facemotion3d','pulse','manual','key','loudness']) definitions[kind]=JSON.parse(await readFile(path.join(root,'public/modules',`${kind}.json`),'utf8'));
  const mouseDef=JSON.parse(await readFile(path.join(root,'public/modules/mouse.json'),'utf8'));
  const twitchDef=JSON.parse(await readFile(path.join(root,'public/modules/twitch.json'),'utf8'));
  const moduleCases=[{label:'mouse-default',modules:[{type:'mouse',name:'mouse',enabled:true,config:{}}]},
    {label:'mouse-custom-disabled',modules:[{type:'mouse',name:'cursor',enabled:false,disabledInputs:['x'],config:{buttons:[{button:'back',name:'side'},{button:'forward',name:'next'},{button:'back',name:'ignored'},{button:'left',name:'side'}]}}]},
    {label:'twitch-mapping',modules:[{type:'twitch',name:'twitch',enabled:true,config:{source:{transport:'twitch',mapping:[{input:'redeem_test',path:'$.payload.event.reward.title',label:'Награда'},{input:'cheer',path:'$.payload.event.bits'},{input:'cheer',path:'$.other',label:'Дубликат'}]}}}]},
    {label:'twitch-normalized',modules:[{type:'twitch',name:'twitch',config:{source:{transport:'twitch',mapping:[{input:' Награда-тест ',path:'$.a'},{input:'nagrada_test',path:'$.dup'},{input:'123 СУПЕР!',path:'$.b'},{input:'Щука Ёж Юла',path:'$.c'},{input:'___',path:'$.ignored'},{input:'очень-длинное-название-награды',path:'$.d'},{input:'a__b',path:'$.e'}]}}}]},
    {label:'external-labels',modules:[{type:'external',name:'bridge',config:{source:{transport:'ws',mapping:[{input:'long_label',path:'$.a',label:'  Очень длинная подпись награды для канала  '},{input:'astral',path:'$.b',label:'1234567890123456789012😀x'},{input:'fallback',path:'$.c',label:'  '}]}}}]},
    {label:'twitch-fallback',modules:[{type:'twitch',name:'stream',enabled:false,config:{source:{transport:'twitch',mapping:[]}}}]},
    {label:'mixed',modules:[{type:'mouse',name:'mouse',enabled:true,config:{}},{type:'twitch',name:'twitch',enabled:true,config:{source:{transport:'twitch',mapping:[{input:'reward',path:'$.event.reward'}]}}}]},
    {label:'static-and-oscillator',modules:[{type:'loudness',name:'mic',config:{}},{type:'key',name:'key',config:{}},{type:'oscillator',name:'osc',config:{frequency:1}}]},
    {label:'manual',modules:[{type:'manual',name:'m',config:{mode:'enum',states:[{name:'idle',label:'Покой'},{name:'walk',label:'Идёт'}]}},{type:'manual',name:'plain',config:{mode:'flag'}},{type:'manual',name:'default',config:{mode:'enum',states:[]}}]},
    {label:'dynamic',modules:[{type:'autoblink',name:'auto',config:{outputs:[{name:'blink',label:'Моргание'},{name:'eye',label:'Глаз'}]}},{type:'autoblink',name:'legacy',config:{name:'slow',label:'Медленно'}},{type:'viseme',name:'mouth',config:{visemes:[{name:'a',label:'А',templates:[]},{name:'o',label:'О',templates:[]}]}},{type:'viseme',name:'default',config:{}},{type:'physics',name:'phys',config:{chains:[{name:'Tail',nodes:[{name:'Tip'},{name:'Base'}]},{name:'Hair',nodes:[{name:'First'}]}]}}]},
    {label:'physics-normalization',modules:[{type:'physics',name:'phys',config:{chains:[null,2,{name:'хвост',nodes:[null,{name:'узел'},{name:'node1'},{name:'node1'},{name:'Node_2'},{}]},{name:'chain1',nodes:[{name:'a'}]},{name:'chain1',nodes:[{name:'b'}]},{name:'',nodes:[]},{}]}}]},
    {label:'external-tracker',modules:[{type:'vtuberstudio',name:'vts',config:{source:{transport:'vtuberstudio',mapping:[{input:'head_x',path:'$.Rotation.x',label:'Голова X'}]}}},{type:'external',name:'bridge',config:{source:{transport:'ws',mapping:[]}}}]}];
  const moduleText=JSON.stringify(moduleCases.map(test=>({...test,items:test.modules.flatMap(module=>{
    const kind=module.type;
    const inputs=kind==='mouse'?[...mouseDef.inputs,...mouseButtons(module).map(item=>({name:item.name,label:mouseButtonLabel(item.button)}))]
      :kind==='oscillator'?pulseInputs(module):kind==='viseme'?visemeInputs(module):kind==='autoblink'?autoBlinkInputs(module):kind==='physics'?physicsInputs(module)
      :kind==='manual'?(manualMode(module)==='enum'?enumInputs(module):definitions.manual.inputs)
      :kind==='key'||kind==='loudness'?definitions[kind].inputs:externalInputs(module,definitions[kind].inputs);
    return inputs.map(input=>({name:`${module.name}.${input.name}`,note:input.label}));
  })})),null,2)+'\n';
  const moduleTarget=path.join(root,'experiments/native-window/rig-demo/tests/fixtures/inspector_module_inputs_reference.json');
  if(process.argv.includes('--check')){if((await readFile(moduleTarget,'utf8')).replaceAll('\r\n','\n')!==moduleText)throw new Error('inspector module inputs reference differs');}else await writeFile(moduleTarget,moduleText);
  const {localNames}=await import(pathToFileURL(path.join(temp,'rename.mjs')));
  const scripts=['a = 1\nb=2\na=3','x=1\nrotation=0\nsizeX=1\ntime=5\nstate=1\nlocal = 3',
    '// comment = 2\na = "{not block}"\non event {\ninside = 1\n}\nafter=2',
    'str = \'he\\\'llo\' // hi\nother = 4','a == 1\nb != 2\nc = 3','x_behaviour=2\ntext="x"\nfoo_bar = 1',
    'event go() {\n x = 1\n}\nlocal=4','}\nname=2\n{\nskip=3\n}\nend=4','a = 1 // {\nb = 2',
    'one = \"str }\"\ntwo=2','a=1\n/* block */\nx=2\nend=3','_a=1\n ABC_2 = 2\n2bad = 3\nbad.name = 4'];
  const namesText=JSON.stringify(scripts.map(script=>({script,names:localNames(script)})),null,2)+'\n';
  const namesTarget=path.join(root,'experiments/native-window/rig-demo/tests/fixtures/inspector_names_reference.json');
  if(process.argv.includes('--check')){if((await readFile(namesTarget,'utf8')).replaceAll('\r\n','\n')!==namesText)throw new Error('inspector names reference differs');}else await writeFile(namesTarget,namesText);
  const {searchParameters}=await import(pathToFileURL(path.join(temp,'parameterSearch.mjs')));
  const groups=[{title:'входы',category:'modules',items:[{name:'mouse.x',note:'Мышь X'},{name:'mouse.y',note:'Мышь Y'},{name:'mic.talking',note:'Голос'},{name:'same',note:'первая'}]},
    {title:'глобальные',items:[{name:'global_speed',note:'скорость'},{name:'same',note:'уникальная заметка'}]},
    {title:'свои переменные',items:[{name:'swing_x'},{name:'same',note:'локальная'}]},
    {title:'прочие',items:[{name:'signal.time'},{name:'emoji😀x',note:'лицо'}]}];
  const queries=['','m','mx','mouse',' ГОЛОС ','sx','уникальная','скр','time','😀x','нет','\uFEFFmouse\uFEFF'];
  const searchText=JSON.stringify({groups,cases:['all','modules','locals','globals'].flatMap(category=>queries.map(query=>({category,query,names:searchParameters(groups,query,category).map(x=>x.name)})))},null,2)+'\n';
  const searchTarget=path.join(root,'experiments/native-window/rig-demo/tests/fixtures/parameter_search_reference.json');
  if(process.argv.includes('--check')){if((await readFile(searchTarget,'utf8')).replaceAll('\r\n','\n')!==searchText)throw new Error('parameter search reference differs');}else await writeFile(searchTarget,searchText);
  const {scalarValue}=await import(pathToFileURL(path.join(temp,'scalarValue.mjs')));
  const scalarTexts=['','   ','0','-0','+1.5','-.25','1.','1e3','-2.5e-2','  1,5  ','1,2,3','1 + 2','mouse.x',' twitch.redeem_test ','a','a.b.c','foo..bar','_x.y_2','1e','Infinity','NaN','false','-Infinity','1e999','+','0xzz','0x10','0Xff','0b101','0B1001','0o12','0O77','0x20000000000000','0x','0b2','0x+1','0b_1','+0x10','-0b1','\u00a01\u00a0','\uFEFFmouse.x\uFEFF','\u20031,5\u2003','\u00851\u0085'];
  const scalarText=JSON.stringify(scalarTexts.map(text=>({text,result:scalarValue(text)})),null,2)+'\n';
  const scalarTarget=path.join(root,'experiments/native-window/rig-demo/tests/fixtures/scalar_value_reference.json');
  if(process.argv.includes('--check')){if((await readFile(scalarTarget,'utf8')).replaceAll('\r\n','\n')!==scalarText)throw new Error('scalar reference differs');}else await writeFile(scalarTarget,scalarText);
  const {compileBaseBindings,baseBindingWatch,normalizeBindingBase}=await import(pathToFileURL(path.join(temp,'baseBindings.mjs')));
  // Saving preflight refuses these cases because the actual WebView changes
  // zero multiplicative bases on load, even if no inspector edit touched them.
  for (const field of ['sizeX','sizeY','opacity']) {
    const base={x:0,y:0,rotation:0,sizeX:1,sizeY:1,skewX:0,skewY:0,opacity:1,visible:1,layer:0,[field]:0};
    if(normalizeBindingBase(base,{[field]:'mouse.x'})[field]!==1 || normalizeBindingBase(base,{})[field]!==0)
      throw new Error(`unexpected WebView zero-base normalization: ${field}`);
  }
  const cases=[['x',10],['y',-4],['rotation',-10],['sizeX',2],['sizeY',-2],['skewX',10],['skewY',-3],['opacity',0.5],['layer',3],
    ['x',10,'y = time'],['x',10,'y = smooth(mouse.y, 100)\nrotation = 7'],['x',10,'// x = ignored\ny = time\n'],['x',10,'// @states {metadata}\ny = time // {note}'],['x',10,'event speak() { mic.talking > 0.5 in 300 }\non speak {\n y = 7\n}'],['x',10,'','mouse.y'],['x',-4,'y = time','mouse.y'],['y',3,'x = time','mouse.x'],['y',-3,'x = time','mouse.y'],['rotation',-15,'x = time','mouse.x'],['rotation',20,'y = time','mouse.y'],['sizeX',2,'y = time','mouse.x'],['sizeY',-2,'x = time','mouse.y'],['x',0,'y = time','twitch.redeem_test']];
  const result=cases.map(([field,value,script='',source='mouse.x'])=>{
    const object={id:'o',script,parentId:null,base:{x:0,y:0,rotation:0,sizeX:1,sizeY:1,skewX:0,skewY:0,opacity:1,visible:1,layer:0},baseBindings:{[field]:source}};
    object.base[field]=value;
    return {object,script:compileBaseBindings(object),watch:baseBindingWatch(object)};
  });
  for(const [field,script] of [['x','  x = -3 // keep'],['y','y = 4'],['rotation','rotation = -12.5'],['sizeX','sizeX = 2'],['sizeY','sizeY = -1']]){
    const object={id:'o',script,parentId:'parent',base:{x:10,y:-4,rotation:-10,sizeX:2,sizeY:-2,skewX:0,skewY:0,opacity:1,visible:1,layer:0},baseBindings:{[field]:'mouse.x'}};
    result.push({object,script:compileBaseBindings(object),watch:baseBindingWatch(object)});
  }
  for(const [field,value] of [['x',10],['y',-4],['rotation',-10],['sizeX',2],['sizeY',-2]]){
    const object={id:'o',script:'y = time',parentId:'parent',base:{x:10,y:-4,rotation:-10,sizeX:2,sizeY:-2,skewX:0,skewY:0,opacity:1,visible:1,layer:0},baseBindings:{[field]:'mouse.x'}};
    // y must have no existing assignment for the narrow append-only path.
    if(field==='y')object.script='x = time';object.base[field]=value;
    result.push({object,script:compileBaseBindings(object),watch:baseBindingWatch(object)});
  }
  const text=JSON.stringify(result,null,2)+'\n';
  if(process.argv.includes('--check')){
    if((await readFile(target,'utf8')).replaceAll('\r\n','\n')!==text)throw new Error('binding reference differs; inspect original and native compiler before regenerating');
  } else await writeFile(target,text);
  console.log('WebView base binding reference: OK');
} finally {await rm(temp,{recursive:true,force:true});}
