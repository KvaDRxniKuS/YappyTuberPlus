import {chatRequest,modelAnswer,modelList,type ChatAnswer,type ChatMessage,type ModelEndpoint,type ModelInfo} from './assistantProtocol';

/** The application supplies transport; browsers must not reach the user's
 * localhost through a remote preview. Redirects must be rejected by transport. */
export interface ModelRequest {url:string;method:'GET'|'POST';body?:string;signal:AbortSignal}
export type ModelTransport=(request:ModelRequest)=>Promise<Response>;
const MAX_RESPONSE_BYTES=4*1024*1024,MAX_REQUEST_BYTES=2*1024*1024;
async function boundedJson(response:Response,signal:AbortSignal):Promise<unknown>{
 if(!response.ok)throw new Error(`Сервер модели вернул HTTP ${response.status}.`);
 const declared=Number(response.headers.get('content-length'));if(Number.isFinite(declared)&&declared>MAX_RESPONSE_BYTES)throw new Error('Ответ модели слишком велик.');
 if(!response.body)throw new Error('Пустой ответ сервера модели.');
 const reader=response.body.getReader(),chunks:Uint8Array[]=[];let size=0;
 try{while(true){if(signal.aborted)throw new DOMException('Запрос отменён','AbortError');const next=await reader.read();if(next.done)break;size+=next.value.byteLength;if(size>MAX_RESPONSE_BYTES)throw new Error('Ответ модели слишком велик.');chunks.push(next.value);}}catch(error){void reader.cancel().catch(()=>{});throw error;}finally{reader.releaseLock();}
 const bytes=new Uint8Array(size);let offset=0;for(const chunk of chunks){bytes.set(chunk,offset);offset+=chunk.byteLength;}
 try{return JSON.parse(new TextDecoder().decode(bytes));}catch{throw new Error('Сервер модели вернул некорректный JSON.');}
}
async function request(transport:ModelTransport,endpoint:ModelEndpoint,path:'/v1/models'|'/v1/chat/completions',payload:unknown|undefined,signal?:AbortSignal,timeoutMs=120_000){
 const body=payload===undefined?undefined:JSON.stringify(payload);if(body&&new TextEncoder().encode(body).byteLength>MAX_REQUEST_BYTES)throw new Error('Контекст запроса модели слишком велик.');
 const controller=new AbortController(),abort=()=>controller.abort();if(signal?.aborted)abort();else signal?.addEventListener('abort',abort,{once:true});
 const timer=setTimeout(abort,timeoutMs);
 try{if(controller.signal.aborted)throw new DOMException('Запрос отменён','AbortError');const response=await transport({url:`${endpoint.origin}${path}`,method:body===undefined?'GET':'POST',body,signal:controller.signal});return await boundedJson(response,controller.signal);}
 finally{clearTimeout(timer);signal?.removeEventListener('abort',abort);}
}
export async function listAssistantModels(transport:ModelTransport,endpoint:ModelEndpoint,signal?:AbortSignal):Promise<ModelInfo[]>{return modelList(await request(transport,endpoint,'/v1/models',undefined,signal));}
export async function askAssistantModel(transport:ModelTransport,endpoint:ModelEndpoint,model:string,messages:ChatMessage[],signal?:AbortSignal):Promise<ChatAnswer>{return modelAnswer(await request(transport,endpoint,'/v1/chat/completions',chatRequest(model,messages),signal));}
