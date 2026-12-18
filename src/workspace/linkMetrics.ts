/** Bounded aggregate counters only. No host IDs, panel contents or payloads.
 * snapshotJsonChars counts JSON used for change detection (layout and panel
 * metadata); transport encoding is separate and is not included. */
export type LinkMetrics={snapshotAttempts:number;snapshotChanges:number;snapshotJsonChars:number;snapshotEncodeMs:number;snapshotPrepareAttempts:number;snapshotPrepareMs:number;panelEncodeAttempts:number;panelEncodeMs:number;frameSent:number;snapshotSent:number;layoutSent:number;otherSent:number;frameAck:number};
const counters:LinkMetrics={snapshotAttempts:0,snapshotChanges:0,snapshotJsonChars:0,snapshotEncodeMs:0,snapshotPrepareAttempts:0,snapshotPrepareMs:0,panelEncodeAttempts:0,panelEncodeMs:0,frameSent:0,snapshotSent:0,layoutSent:0,otherSent:0,frameAck:0};
export function recordSnapshot(chars:number,ms:number,changed:boolean){counters.snapshotAttempts++;counters.snapshotJsonChars+=chars;counters.snapshotEncodeMs+=ms;if(changed)counters.snapshotChanges++;}
export function recordSnapshotPreparation(ms:number){counters.snapshotPrepareAttempts++;counters.snapshotPrepareMs+=ms;}
export function recordPanelEncode(ms:number){counters.panelEncodeAttempts++;counters.panelEncodeMs+=ms;}
export function recordLinkSend(type:string){if(type==='frame')counters.frameSent++;else if(type==='snapshot')counters.snapshotSent++;else if(type==='layout')counters.layoutSent++;else counters.otherSent++;}
export function recordFrameAck(){counters.frameAck++;}
export function readLinkMetrics():LinkMetrics{return {...counters};}
export function linkMetricsDelta(start:LinkMetrics,end=readLinkMetrics()):LinkMetrics{return Object.fromEntries((Object.keys(start) as (keyof LinkMetrics)[]).map(key=>[key,end[key]-start[key]])) as LinkMetrics;}
