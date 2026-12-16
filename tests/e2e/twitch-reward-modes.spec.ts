import {test,expect} from '@playwright/test';
import {ExternalSourceHost} from '../../src/modules/sources';
import {rewardRule} from '../../src/modules/twitch';
import {readExternalSource} from '../../src/modules/external';

test('reward timed, toggle and timed-toggle use independent values and expiry',()=>{
 let now=1000;const original=Date.now;Date.now=()=>now;
 try{
  const rules=[{...rewardRule('Timed'),holdMs:100},{...rewardRule('Toggle'),rewardMode:'toggle' as const},{...rewardRule('Both'),rewardMode:'timed-toggle' as const,holdMs:100}];
  const source=readExternalSource({source:{transport:'ws',url:'',mapping:rules}});expect(source.mapping.map(r=>r.rewardMode)).toEqual([undefined,'toggle','timed-toggle']);
  const host=new ExternalSourceHost();host.sync([{name:'twitch',source}]);const entry=(host as any).entries.get('twitch');
  const send=(title:string)=>(host as any).ingest(entry,JSON.stringify({subscription:{type:'channel.channel_points_custom_reward_redemption.add'},payload:{event:{reward:{title}}}}));
  send('Timed');send('Toggle');send('Both');expect(host.values('twitch')).toMatchObject({redeem_timed:1,redeem_toggle:1,redeem_both:1});
  now+=50;send('Toggle');send('Both');expect(host.values('twitch')).toMatchObject({redeem_timed:1,redeem_toggle:0,redeem_both:0});
  send('Both');now+=101;send('Both');expect(host.values('twitch')).toMatchObject({redeem_timed:0,redeem_both:1});
  now+=101;expect(host.values('twitch').redeem_both).toBe(0);host.dispose();
 }finally{Date.now=original;}
});
