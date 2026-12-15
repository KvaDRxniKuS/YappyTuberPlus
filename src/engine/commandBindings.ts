const KEY='yappy.command-bindings.v1';
export const APP_COMMANDS=[{id:'save',label:'Сохранить',key:'Mod+KeyS'},{id:'saveAs',label:'Сохранить как',key:'Mod+Shift+KeyS'},{id:'undo',label:'Отменить',key:'Mod+KeyZ'},{id:'redo',label:'Повторить',key:'Mod+Shift+KeyZ'},{id:'rename',label:'Переименовать',key:'F2'},{id:'up',label:'Объект выше',key:'Alt+ArrowUp'},{id:'down',label:'Объект ниже',key:'Alt+ArrowDown'},{id:'pause',label:'Пауза',key:'KeyK'},{id:'stop',label:'Стоп',key:'Shift+KeyK'}] as const;
export type AppCommand=typeof APP_COMMANDS[number]['id'];
export function readCommandBindings():Record<string,string>{try{const raw=JSON.parse(localStorage.getItem(KEY)??'{}');return Object.fromEntries(Object.entries(raw).filter(([id,key])=>APP_COMMANDS.some(c=>c.id===id)&&typeof key==='string')) as Record<string,string>;}catch{return {};}}
export function commandKey(event:Pick<KeyboardEvent,'ctrlKey'|'metaKey'|'altKey'|'shiftKey'|'code'>){return `${event.ctrlKey||event.metaKey?'Mod+':''}${event.altKey?'Alt+':''}${event.shiftKey?'Shift+':''}${event.code}`;}
export function commandMatches(id:AppCommand,event:KeyboardEvent){const bindings=readCommandBindings();if(commandKey(event)===(bindings[id]??APP_COMMANDS.find(c=>c.id===id)!.key))return true;return id==='redo'&&!bindings.redo&&commandKey(event)==='Mod+KeyY';}
export function writeCommandBinding(id:AppCommand,event:KeyboardEvent){
 const key=commandKey(event);if(!/^(?:(?:Mod\+)?(?:Alt\+)?(?:Shift\+)?)(?:Key[A-Z]|F[2-9]|F1[0-2]|ArrowUp|ArrowDown)$/.test(key))throw new Error('Выберите букву, F2–F12 или стрелку вверх/вниз.');
 if(!event.ctrlKey&&!event.metaKey&&!event.altKey&&/^Key[A-Z]$/.test(event.code)&&event.code!=='KeyK')throw new Error('Буквы без Ctrl/Alt зарезервированы для инструментов сцены.');
 const bindings=readCommandBindings();if(APP_COMMANDS.some(c=>c.id!==id&&(bindings[c.id]??c.key)===key))throw new Error('Сочетание занято другой командой.');
 if(['Mod+KeyA','Mod+KeyC','Mod+KeyV','Mod+KeyX','Mod+KeyR','Mod+KeyP','Alt+F4'].includes(key))throw new Error('Сочетание зарезервировано редактором или системой.');
 bindings[id]=key;localStorage.setItem(KEY,JSON.stringify(bindings));return bindings;
}
export function resetCommandBindings(){localStorage.removeItem(KEY);}
export function commandLabel(id:AppCommand){return (readCommandBindings()[id]??APP_COMMANDS.find(c=>c.id===id)!.key).replace('Mod+','Ctrl/Cmd+').replace(/Key/g,'').replace('ArrowUp','↑').replace('ArrowDown','↓');}
