import {test,expect} from '@playwright/test';
import {createLinkEndpoint} from '../../src/workspace/linkEndpoint';
import type {LinkMessage} from '../../src/workspace/linkBus';

test('Tauri-style delivery to every endpoint cannot self-echo owner drag broadcasts',()=>{
 const queue:LinkMessage[]=[],received:string[]=[];
 const owner=createLinkEndpoint('session',message=>{
  received.push('owner');queue.push(owner.encode({...message,host:'child'}));
 },'owner');
 const child=createLinkEndpoint('session',()=>received.push('child'),'child');
 queue.push(child.encode({session:'session',host:'child',type:'drag-state',drag:{source:'child',panel:'object'}}));
 let deliveries=0;
 while(queue.length){expect(++deliveries).toBeLessThan(5);const next=queue.shift()!;owner.accept(next);child.accept(next);}
 expect(received).toEqual(['owner','child']);
});
test('endpoints isolate sessions, reject malformed messages and ignore deliveries after teardown',()=>{
 const messages:LinkMessage[]=[],endpoint=createLinkEndpoint('s',m=>messages.push(m),'id');
 for(const bad of [null,[],{session:'other',host:'h',type:'hello'},{session:'s',host:1,type:'hello'},endpoint.encode({session:'s',host:'h',type:'hello'})])endpoint.accept(bad);
 expect(messages).toEqual([]);endpoint.accept({session:'s',host:'h',type:'hello',endpoint:'peer'});expect(messages).toHaveLength(1);
 endpoint.close();endpoint.accept({session:'s',host:'h',type:'hello',endpoint:'peer'});expect(messages).toHaveLength(1);
});

test('native workspace messages are addressed only to the intended host or owner',async()=>{
 const {nativeLinkTarget}=await import('../../src/workspace/linkBus');
 expect(nativeLinkTarget('abc-123',false)).toBe('dock-abc-123');
 expect(nativeLinkTarget('host/unsafe',false)).toBe('dock-host-unsafe');
 expect(nativeLinkTarget('abc-123',true)).toBe('main');
});
