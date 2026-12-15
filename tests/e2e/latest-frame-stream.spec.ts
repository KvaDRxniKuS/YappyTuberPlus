import {test,expect} from '@playwright/test';
import {LatestFrameStream} from '../../src/workspace/latestFrameStream';
test('slow hosts retain only latest visual frame; acks release one frame and stale acks cannot release another',()=>{
 const sent:{host:string;frame:number;sequence:number}[]=[];const stream=new LatestFrameStream<number>((host,frame,sequence)=>sent.push({host,frame,sequence}));
 for(let i=0;i<10000;i++)stream.offer('slow',i);
 expect(sent.map(v=>v.frame)).toEqual([0]);stream.offer('fast',12);expect(sent).toHaveLength(2);
 stream.acknowledge('slow',sent[0].sequence);expect(sent.at(-1)?.frame).toBe(9999);
 stream.offer('slow',10000);stream.acknowledge('slow',sent[0].sequence);expect(sent).toHaveLength(3);
 stream.acknowledge('slow',sent[2].sequence);expect(sent.at(-1)?.frame).toBe(10000);
 stream.retain(new Set(['slow']));expect(stream.size).toBe(1);stream.clear();expect(stream.size).toBe(0);
});
test('lost ack and reloaded endpoint recover without replaying old frames',()=>{
 let now=0;const sent:{frame:number;sequence:number}[]=[];const stream=new LatestFrameStream<number>((_,frame,sequence)=>sent.push({frame,sequence}),()=>now);
 stream.offer('a',1);now=3001;stream.offer('a',2);expect(sent.map(v=>v.frame)).toEqual([1,2]);stream.reset('a');stream.offer('a',3);stream.acknowledge('a',sent[1].sequence);expect(sent.map(v=>v.frame)).toEqual([1,2,3]);
});
test('identical immutable frames are suppressed but bootstrap force and lost ACK still work',()=>{
 let now=0;const sent:{frame:object;sequence:number}[]=[];const stream=new LatestFrameStream<object>((_,frame,sequence)=>sent.push({frame,sequence}),()=>now),frame={id:1};
 stream.offer('a',frame);stream.offer('a',frame);stream.acknowledge('a',sent[0].sequence);expect(sent).toHaveLength(1);
 stream.offer('a',frame,true);stream.offer('a',frame,true);stream.offer('a',frame);expect(sent).toHaveLength(2);stream.acknowledge('a',sent[1].sequence);expect(sent).toHaveLength(3);
 now=3001;stream.offer('a',frame);expect(sent).toHaveLength(4);stream.reset('a');stream.offer('a',frame);expect(sent).toHaveLength(5);
});
