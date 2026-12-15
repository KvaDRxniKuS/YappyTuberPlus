const KEY='yappy.tool-bindings.v1';
export function readToolBindings():Record<string,string>{try{const raw=JSON.parse(localStorage.getItem(KEY)??'{}');return raw&&typeof raw==='object'?Object.fromEntries(Object.entries(raw).filter(([key,value])=>typeof key==='string'&&typeof value==='string'&&/^Key[A-Z]$/.test(value))) as Record<string,string>:{};}catch{return {};}}
export function writeToolBinding(tool:string,code:string,defaults:readonly {tool:string;code:string}[]){
 if(!/^Key[A-Z]$/.test(code)||code==='KeyK')throw new Error('Выберите отдельную букву, кроме K (пауза).');
 if(defaults.some(item=>item.tool!==tool&&(readToolBindings()[item.tool]??item.code)===code))throw new Error('Клавиша занята другим инструментом сцены.');
 const next={...readToolBindings(),[tool]:code};localStorage.setItem(KEY,JSON.stringify(next));window.dispatchEvent(new Event('yappy-tool-bindings'));return next;
}
export function resetToolBindings(){localStorage.removeItem(KEY);window.dispatchEvent(new Event('yappy-tool-bindings'));}
