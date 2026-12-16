import {test,expect} from '@playwright/test';
import {modelEndpoint,modelList,modelAnswer,chatRequest} from '../../src/engine/assistantProtocol';
test('model endpoint uses explicitly configured address and port only',()=>{
 expect(modelEndpoint('127.0.0.1',1234).origin).toBe('http://127.0.0.1:1234');expect(modelEndpoint('https://example.org',8080).origin).toBe('https://example.org:8080');expect(modelEndpoint('[::1]',1234).origin).toBe('http://[::1]:1234');
 for(const address of ['file:///tmp/x','http://user:pass@example.org','http://host:1234','http://host:80','http://host/path','http://host/?x=y'])expect(()=>modelEndpoint(address,1234)).toThrow();for(const port of [0,65536,1.5,NaN])expect(()=>modelEndpoint('localhost',port)).toThrow();
});
test('model discovery validates shape and de-duplicates identifiers',()=>{
 expect(modelList({data:[{id:'model-a'},{id:'model-a'},null,{id:'model-b'},{}]})).toEqual([{id:'model-a'},{id:'model-b'}]);expect(()=>modelList({data:'bad'})).toThrow();
});
test('chat payload and responses fail closed on malformed data or tool calls',()=>{
 const messages=[{role:'user' as const,content:'Привет'}];expect(chatRequest('model',messages)).toEqual({model:'model',messages,stream:false});expect(()=>chatRequest('',messages)).toThrow();
 expect(modelAnswer({choices:[{message:{role:'assistant',content:'Здравствуйте'},finish_reason:'stop'}]})).toEqual({content:'Здравствуйте',finishReason:'stop'});
 expect(()=>modelAnswer({choices:[{message:{content:null,tool_calls:[{id:'x'}]}}]})).toThrow('действия не выполнены');expect(()=>modelAnswer({choices:[]})).toThrow();
});
