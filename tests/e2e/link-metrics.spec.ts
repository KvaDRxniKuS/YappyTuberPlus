import {test,expect} from '@playwright/test';
import {readLinkMetrics,linkMetricsDelta,recordLinkSend,recordFrameAck,recordSnapshotPreparation} from '../../src/workspace/linkMetrics';
import {SnapshotCache} from '../../src/workspace/snapshotCache';
test('linked transport metrics count bounded aggregate work without recording payload',()=>{
 const start=readLinkMetrics(),cache=new SnapshotCache();cache.changed('private-host',{secret:'private-value'});cache.changed('private-host',{secret:'private-value'});recordSnapshotPreparation(12);recordLinkSend('frame');recordLinkSend('snapshot');recordFrameAck();const result=linkMetricsDelta(start);
 expect(result).toMatchObject({snapshotAttempts:2,snapshotChanges:1,snapshotPrepareAttempts:1,snapshotPrepareMs:12,frameSent:1,snapshotSent:1,frameAck:1});expect(result.snapshotJsonChars).toBeGreaterThan(0);expect(JSON.stringify(result)).not.toContain('private');
});
