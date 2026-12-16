/** OpenAI-compatible LM Studio protocol helpers. Network transport is injected;
 * model responses and addresses are untrusted. This module does not grant tools. */
export interface ModelEndpoint {origin:string}
export interface ModelInfo {id:string}
export interface ChatMessage {role:'system'|'user'|'assistant';content:string}
export interface ChatAnswer {content:string;finishReason:string|null}
const isRecord=(x:unknown):x is Record<string,unknown>=>!!x&&typeof x==='object'&&!Array.isArray(x);
export function modelEndpoint(address:string,port:number):ModelEndpoint{
 if(!Number.isInteger(port)||port<1||port>65535)throw new Error('Порт модели должен быть от 1 до 65535.');
 let url:URL;try{url=new URL(address.includes('://')?address:`http://${address}`);}catch{throw new Error('Неверный адрес сервера модели.');}
 const authority=(address.includes('://')?address.slice(address.indexOf('://')+3):address).split(/[/?#]/,1)[0];
 const explicitPort=authority.startsWith('[')?!authority.endsWith(']'):authority.includes(':');
 if(!['http:','https:'].includes(url.protocol)||url.username||url.password||url.search||url.hash||url.pathname!=='/'||url.port||explicitPort)throw new Error('Укажите только адрес сервера без пути, порта и учётных данных.');
 url.port=String(port);return {origin:url.origin};
}
export function modelList(raw:unknown):ModelInfo[]{
 if(!isRecord(raw)||!Array.isArray(raw.data))throw new Error('Сервер вернул неверный список моделей.');
 const ids=new Set<string>(),result:ModelInfo[]=[];
 for(const item of raw.data){if(!isRecord(item)||typeof item.id!=='string'||!item.id||ids.has(item.id))continue;ids.add(item.id);result.push({id:item.id});}
 return result;
}
/** Non-streaming text-only responses; tool calls are deliberately not executed. */
export function modelAnswer(raw:unknown):ChatAnswer{
 if(!isRecord(raw)||!Array.isArray(raw.choices)||!isRecord(raw.choices[0])||!isRecord(raw.choices[0].message))throw new Error('Сервер вернул некорректный ответ модели.');
 const choice=raw.choices[0],message=choice.message as Record<string,unknown>;
 if(Array.isArray(message.tool_calls)&&message.tool_calls.length)throw new Error('Вызовы инструментов пока не поддерживаются; действия не выполнены.');
 if(typeof message.content!=='string')throw new Error('Ответ модели не содержит текста.');
 return {content:message.content,finishReason:typeof choice.finish_reason==='string'?choice.finish_reason:null};
}
export function chatRequest(model:string,messages:ChatMessage[]){
 if(!model.trim()||!messages.length||messages.some(message=>!['system','user','assistant'].includes(message.role)||typeof message.content!=='string'))throw new Error('Не выбрана модель или неверный контекст.');
 return {model,messages:messages.map(message=>({role:message.role,content:message.content})),stream:false};
}
