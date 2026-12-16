import {isTauri} from '../engine/presetFile';
import {modelEndpoint,modelList,type ModelInfo} from '../engine/assistantProtocol';
import type {AssistantConnectionPreference} from '../engine/editorPreferences';
/** Only called in the owner; the browser never makes a localhost request. */
export async function discoverAssistantModels(connection:AssistantConnectionPreference):Promise<ModelInfo[]>{
 modelEndpoint(connection.address,connection.port);
 if(!isTauri())throw new Error('Проверка локального сервера доступна только в приложении, не в браузере.');
 const {invoke}=await import('@tauri-apps/api/core');
 const text=await invoke<string>('assistant_discover_models',{address:connection.address,port:connection.port});
 let value:unknown;try{value=JSON.parse(text);}catch{throw new Error('Сервер модели вернул некорректный JSON.');}
 return modelList(value);
}
