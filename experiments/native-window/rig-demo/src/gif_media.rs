//! Bounded animated GIF decoding and timeline preparation. Not yet wired into
//! the preview or GPU. Frames are decoded by the established image/gif codec;
//! this module neither changes projects nor claims browser playback parity.
use crate::project_images::Image;
use image::{AnimationDecoder,ImageDecoder};
use std::{io::Cursor,rc::Rc};
const MAX_ENCODED:usize=32*1024*1024;
const MAX_PIXELS:usize=8*1024*1024;
const MAX_FRAMES:usize=256;
const MAX_RGBA:usize=128*1024*1024;

#[derive(Debug)]
pub struct GifMedia {pub frames:Vec<Rc<Image>>,ends_ms:Vec<f64>,plays:Option<u32>}
/// Scan structure without decompressing image data. Returns frame count and
/// Netscape loop semantics; bounds and trailer are checked before allocation.
fn metadata(bytes:&[u8])->Result<(usize,Option<u32>),String>{
 if bytes.len()>MAX_ENCODED || bytes.len()<13 || !matches!(&bytes[..6],b"GIF87a"|b"GIF89a"){return Err("GIF: invalid header or size".into());}
 let mut at=13usize;let packed=bytes[10];if packed&0x80!=0{at=at.checked_add(3usize<<((packed&7)+1)).ok_or("GIF: invalid palette")?;}
 if at>bytes.len(){return Err("GIF: truncated palette".into());}
 let(mut frames,mut plays,mut saw_loop)=(0usize,Some(1u32),false);
 fn blocks<'a>(bytes:&'a [u8],at:&mut usize)->Result<[Option<&'a [u8]>;2],String>{let mut result=[None,None];let mut count=0usize;loop{let n=*bytes.get(*at).ok_or("GIF: truncated blocks")? as usize;*at+=1;if n==0{return Ok(result);}let end=at.checked_add(n).filter(|end|*end<=bytes.len()).ok_or("GIF: truncated block")?;if count<2{result[count]=Some(&bytes[*at..end]);}count=count.saturating_add(1);*at=end;}}
 loop {let marker=*bytes.get(at).ok_or("GIF: missing trailer")?;at+=1;match marker {
  0x3b=>break,
  0x21=>{let label=*bytes.get(at).ok_or("GIF: truncated extension")?;at+=1;let parts=blocks(bytes,&mut at)?;if label==0xff && parts[0].is_some_and(|p|p==b"NETSCAPE2.0"||p==b"ANIMEXTS1.0") {if saw_loop{return Err("GIF: repeated loop extension".into());}let p=parts[1].filter(|p|p.len()==3 && p[0]==1).ok_or("GIF: invalid loop extension")?;let repeat=u16::from_le_bytes([p[1],p[2]]) as u32;plays=if repeat==0{None}else{Some(repeat+1)};saw_loop=true;}},
  0x2c=>{let end=at.checked_add(9).filter(|end|*end<=bytes.len()).ok_or("GIF: truncated frame")?;let flags=bytes[at+8];at=end;if flags&0x80!=0{at=at.checked_add(3usize<<((flags&7)+1)).filter(|end|*end<=bytes.len()).ok_or("GIF: truncated local palette")?;}at=at.checked_add(1).filter(|end|*end<=bytes.len()).ok_or("GIF: missing LZW code size")?;blocks(bytes,&mut at)?;frames=frames.checked_add(1).filter(|n|*n<=MAX_FRAMES).ok_or("GIF: frame budget exceeded")?;},
  _=>return Err("GIF: invalid block marker".into()),
 }}
 if frames==0{return Err("GIF: no frames".into());}Ok((frames,plays))
}
/// Decode a genuinely single-frame GIF for the static preview. Animated GIFs
/// are rejected before frame decompression rather than silently freezing on
/// their first frame. Animation timing remains a separate unsupported path.
pub(crate) fn decode_still(bytes:&[u8])->Result<Image,&'static str>{
 let (count,_)=metadata(bytes).map_err(|_|"invalid GIF image")?;
 if count!=1{return Err("animated GIF is not supported");}
 let gif=GifMedia::decode(bytes).map_err(|_|"invalid GIF image")?;
 let image=gif.frames.into_iter().next().ok_or("invalid GIF image")?;
 Rc::try_unwrap(image).map_err(|_|"invalid GIF image")
}
impl GifMedia {
 pub fn decode(bytes:&[u8])->Result<Self,String>{Self::decode_with_frame_budget(bytes,MAX_RGBA)}
 /// Bound retained frame bytes before decoding any frame. Codec scratch space,
 /// encoded input, and other scene resources are outside this byte budget.
 pub(crate) fn decode_with_frame_budget(bytes:&[u8],frame_budget:usize)->Result<Self,String>{
  let(count,plays)=metadata(bytes)?;let mut decoder=image::codecs::gif::GifDecoder::new(Cursor::new(bytes)).map_err(|_|"GIF: invalid header")?;let(w,h)=decoder.dimensions();
  let pixels=(w as usize).checked_mul(h as usize).filter(|n|*n>0&&*n<=MAX_PIXELS).ok_or("GIF: image budget exceeded")?;let len=pixels.checked_mul(4).ok_or("GIF: image budget exceeded")?;
  if w>8192||h>8192||len.checked_mul(count).is_none_or(|n|n>MAX_RGBA||n>frame_budget){return Err("GIF: animation budget exceeded".into());}
  let mut limits=image::Limits::default();limits.max_image_width=Some(8192);limits.max_image_height=Some(8192);limits.max_alloc=Some(MAX_RGBA as u64);decoder.set_limits(limits).map_err(|_|"GIF: image budget exceeded")?;
  let mut frames=Vec::new();let mut ends=Vec::new();let mut total=0.;
  for frame in decoder.into_frames(){let frame=frame.map_err(|_|"GIF: invalid frame")?;let(n,d)=frame.delay().numer_denom_ms();if d==0{return Err("GIF: invalid delay".into());}let delay=n as f64/d as f64;
   // Tentative browser-compatible delay floor; requires real WebView timing verification.
   total+=if delay<11. {100.}else{delay};if !total.is_finite(){return Err("GIF: invalid duration".into());}
   let rgba=frame.into_buffer();if rgba.dimensions()!=(w,h) || rgba.as_raw().len()!=len{return Err("GIF: invalid frame dimensions".into());}
   frames.push(Rc::new(Image{width:w,height:h,rgba:rgba.into_raw()}));ends.push(total);
  }
  if frames.len()!=count{return Err("GIF: frame count mismatch".into());}Ok(Self{frames,ends_ms:ends,plays})
 }
 /// Elapsed wall time since the image was attached, milliseconds. A finite
 /// animation holds its last frame after its final cycle.
 pub fn frame_at(&self,elapsed_ms:f64)->Result<usize,String>{
  if !elapsed_ms.is_finite()||elapsed_ms<0.||self.frames.is_empty(){return Err("GIF: invalid elapsed time".into());}
  let duration=*self.ends_ms.last().ok_or("GIF: no frames")?;
  if self.plays.is_some_and(|p|elapsed_ms>=duration*p as f64){return Ok(self.frames.len()-1);}
  let t=elapsed_ms%duration;Ok(self.ends_ms.partition_point(|end|*end<=t).min(self.frames.len()-1))
 }
}
/// CPU-side staging for texture updates; no GPU calls are made here. The
/// caller must publish the entire batch before committing it and separately
/// guard device loss, window membership and project replacement.
pub struct GifFrameState {entries:Vec<GifEntry>,origin_ms:f64,last_ms:f64,revision:u64,token:Rc<()>}
struct GifEntry {index:u32,gif:Rc<GifMedia>,current:Option<usize>}
pub struct GifFrameBatch {revision:u64,now_ms:f64,updates:Vec<GifFrameUpdate>,token:Rc<()>}
pub struct GifFrameUpdate {pub index:u32,pub image:Rc<Image>,before:Option<usize>,after:usize}
impl GifFrameBatch {pub fn updates(&self)->&[GifFrameUpdate]{&self.updates}}
impl GifFrameState {
 pub fn new(mut sources:Vec<(u32,Rc<GifMedia>)>,origin_ms:f64)->Result<Self,String>{
  if !origin_ms.is_finite()||origin_ms<0.||sources.len()>MAX_FRAMES{return Err("GIF: invalid frame sources".into());}sources.sort_by_key(|v|v.0);if sources.windows(2).any(|w|w[0].0==w[1].0){return Err("GIF: duplicate texture index".into());}
  Ok(Self{entries:sources.into_iter().map(|(index,gif)|GifEntry{index,gif,current:None}).collect(),origin_ms,last_ms:origin_ms,revision:0,token:Rc::new(())})
 }
 /// Resolve every source, including unchanged ones, for a newly created
 /// window or GPU cache. This snapshot does not advance the timeline.
 pub(crate) fn snapshot(&self,now_ms:f64)->Result<Vec<(u32,Rc<Image>)>,String>{
  if !now_ms.is_finite()||now_ms<self.last_ms{return Err("GIF: invalid or backward time".into());}let mut images=Vec::new();let mut bytes=0usize;
  for entry in &self.entries {let frame=entry.gif.frame_at(now_ms-self.origin_ms)?;let image=entry.gif.frames.get(frame).ok_or("GIF: missing frame")?.clone();bytes=bytes.checked_add(image.rgba.len()).filter(|n|*n<=MAX_RGBA).ok_or("GIF: snapshot budget exceeded")?;images.push((entry.index,image));}Ok(images)
 }
 pub fn prepare(&self,now_ms:f64)->Result<GifFrameBatch,String>{
  if !now_ms.is_finite()||now_ms<self.last_ms{return Err("GIF: invalid or backward time".into());}let mut updates=Vec::new();let mut bytes=0usize;
  for entry in &self.entries {let after=entry.gif.frame_at(now_ms-self.origin_ms)?;if entry.current==Some(after){continue;}let image=entry.gif.frames.get(after).ok_or("GIF: missing frame")?.clone();bytes=bytes.checked_add(image.rgba.len()).filter(|n|*n<=MAX_RGBA).ok_or("GIF: update budget exceeded")?;updates.push(GifFrameUpdate{index:entry.index,image,before:entry.current,after});}
  Ok(GifFrameBatch{revision:self.revision,now_ms,updates,token:self.token.clone()})
 }
 /// Preflight without mutating state, for callers coordinating other resources.
 pub fn validate(&self,batch:&GifFrameBatch)->Result<(),String>{
  if !Rc::ptr_eq(&batch.token,&self.token)||batch.revision!=self.revision||!batch.now_ms.is_finite()||batch.now_ms<self.last_ms{return Err("GIF: stale frame batch".into());}
  self.revision.checked_add(1).ok_or("GIF: revision exhausted")?;
  let mut updates=batch.updates.iter();
  for entry in &self.entries {let after=entry.gif.frame_at(batch.now_ms-self.origin_ms)?;if entry.current==Some(after){continue;}
   let update=updates.next().ok_or("GIF: incomplete frame batch")?;
   if update.index!=entry.index||entry.current!=update.before||after!=update.after||!Rc::ptr_eq(entry.gif.frames.get(after).ok_or("GIF: missing frame")?,&update.image){return Err("GIF: stale frame update".into());}
  }
  if updates.next().is_some(){return Err("GIF: unexpected frame update".into());}Ok(())
 }
 pub fn commit(&mut self,batch:GifFrameBatch)->Result<(),String>{self.validate(&batch)?;self.commit_prevalidated(batch);Ok(())}
 // Caller validates immediately beforehand with no intervening mutation.
 pub(crate) fn commit_prevalidated(&mut self,batch:GifFrameBatch){
  for update in batch.updates {let i=self.entries.binary_search_by_key(&update.index,|e|e.index).expect("validated GIF source");self.entries[i].current=Some(update.after);}
  self.last_ms=batch.now_ms;self.revision+=1;
 }
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn incomplete_and_reordered_batches_do_not_advance_timeline(){
  let gif=Rc::new(GifMedia::decode(include_bytes!("../tests/fixtures/media-loop.gif")).unwrap());let mut state=GifFrameState::new(vec![(1,gif.clone()),(2,gif)],0.).unwrap();
  let mut incomplete=state.prepare(0.).unwrap();incomplete.updates.pop();assert!(state.validate(&incomplete).is_err());assert!(state.commit(incomplete).is_err());
  let mut reordered=state.prepare(0.).unwrap();reordered.updates.reverse();assert!(state.validate(&reordered).is_err());assert!(state.commit(reordered).is_err());
  let batch=state.prepare(0.).unwrap();assert_eq!(batch.updates().len(),2);state.commit(batch).unwrap();let next=state.prepare(150.).unwrap();assert_eq!(next.updates().len(),2);
 }
 #[test] fn frame_batches_are_sorted_transactional_and_reject_stale_work(){
  let gif=Rc::new(GifMedia::decode(include_bytes!("../tests/fixtures/media-loop.gif")).unwrap());assert!(GifFrameState::new(vec![(3,gif.clone()),(3,gif.clone())],0.).is_err());let mut state=GifFrameState::new(vec![(9,gif.clone()),(2,gif)],10.).unwrap();let stale=state.prepare(10.).unwrap();let other=GifFrameState::new(vec![],10.).unwrap();assert!(state.commit(other.prepare(10.).unwrap()).is_err());let first=state.prepare(10.).unwrap();assert_eq!(first.updates().iter().map(|v|v.index).collect::<Vec<_>>(),vec![2,9]);state.commit(first).unwrap();assert!(state.commit(stale).is_err());let unchanged=state.prepare(100.).unwrap();assert!(unchanged.updates().is_empty());state.commit(unchanged).unwrap();assert!(state.prepare(99.).is_err());let next=state.prepare(160.).unwrap();assert_eq!(next.updates().len(),2);assert_eq!(&next.updates()[0].image.rgba[..4],&[0,0,255,255]);state.commit(next).unwrap();assert!(state.prepare(170.).unwrap().updates().is_empty());
 }
 #[test] fn animated_file_mask_disposal_moves_transparency(){
  let gif=GifMedia::decode(include_bytes!("../tests/fixtures/media-mask.gif")).unwrap();assert_eq!(gif.frames.len(),2);assert_eq!((gif.frames[0].width,gif.frames[0].height),(4,4));
  let pngs:[&[u8];2]=[include_bytes!("../tests/fixtures/media-mask-frame-0.png"),include_bytes!("../tests/fixtures/media-mask-frame-1.png")];
  for (i,frame) in gif.frames.iter().enumerate(){let mut reader=png::Decoder::new(std::io::Cursor::new(pngs[i])).read_info().unwrap();let mut expected=vec![0;reader.output_buffer_size()];let info=reader.next_frame(&mut expected).unwrap();assert_eq!(info.color_type,png::ColorType::Rgba);expected.truncate(info.buffer_size());assert_eq!(frame.rgba,expected);for y in 0..4usize{for x in 0..4usize{let alpha=frame.rgba[(y*4+x)*4+3];assert_eq!(alpha,if (x<2)==(i==0){255}else{0},"frame {i} at {x},{y}");}}}
  assert_eq!(gif.frame_at(149.).unwrap(),0);assert_eq!(gif.frame_at(150.).unwrap(),1);assert_eq!(gif.frame_at(400.).unwrap(),0);
 }
 #[test] fn total_frame_budget_is_checked_before_decode(){
  let bytes=include_bytes!("../tests/fixtures/media-loop.gif");
  assert!(GifMedia::decode_with_frame_budget(bytes,31).is_err());
  let gif=GifMedia::decode_with_frame_budget(bytes,32).unwrap();assert_eq!(gif.frames.len(),2);assert_eq!(gif.frames.iter().map(|f|f.rgba.len()).sum::<usize>(),32);
  assert!(GifMedia::decode_with_frame_budget(bytes,0).is_err());
 }
 #[test] fn partial_frames_restore_previous_and_clear_background(){
  // Independently composited with Pillow from a GIF with partial rectangles,
  // transparency, disposal=3 (restore previous), and disposal=2 (clear).
  let gif=GifMedia::decode(include_bytes!("../tests/fixtures/media-disposal.gif")).unwrap();
  let pngs:[&[u8];4]=[include_bytes!("../tests/fixtures/media-disposal-frame-0.png"),include_bytes!("../tests/fixtures/media-disposal-frame-1.png"),include_bytes!("../tests/fixtures/media-disposal-frame-2.png"),include_bytes!("../tests/fixtures/media-disposal-frame-3.png")];
  assert_eq!(gif.frames.len(),pngs.len());for (frame,png) in gif.frames.iter().zip(pngs){let mut reader=png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();let mut rgba=vec![0;reader.output_buffer_size()];let info=reader.next_frame(&mut rgba).unwrap();assert_eq!((info.width,info.height,info.color_type),(6,4,png::ColorType::Rgba));rgba.truncate(info.buffer_size());assert_eq!(frame.rgba,rgba);}
  for (time,index) in [(0.,0),(119.,0),(120.,1),(299.,1),(300.,2),(529.,2),(530.,3),(799.,3),(800.,0)]{assert_eq!(gif.frame_at(time).unwrap(),index);}
 }
 #[test] fn decoded_frames_and_infinite_timeline(){let gif=GifMedia::decode(include_bytes!("../tests/fixtures/media-loop.gif")).unwrap();assert_eq!(gif.frames.len(),2);assert_eq!(&gif.frames[0].rgba[..4],&[255,0,0,255]);assert_eq!(&gif.frames[1].rgba[..4],&[0,0,255,255]);for(t,expected)in [(0.,0),(149.,0),(150.,1),(399.,1),(400.,0),(550.,1)]{assert_eq!(gif.frame_at(t).unwrap(),expected);}}
 #[test] fn finite_loops_hold_the_last_frame(){let once=GifMedia::decode(include_bytes!("../tests/fixtures/media-once.gif")).unwrap();assert_eq!(once.frame_at(400.).unwrap(),1);let twice=GifMedia::decode(include_bytes!("../tests/fixtures/media-twice.gif")).unwrap();assert_eq!(twice.frame_at(400.).unwrap(),0);assert_eq!(twice.frame_at(800.).unwrap(),1);}
 #[test] fn short_delays_and_bad_data_fail_safely(){let gif=GifMedia::decode(include_bytes!("../tests/fixtures/media-short.gif")).unwrap();assert_eq!(gif.frame_at(99.).unwrap(),0);assert_eq!(gif.frame_at(100.).unwrap(),1);assert_eq!(gif.frame_at(200.).unwrap(),0);assert!(gif.frame_at(f64::NAN).is_err());assert!(gif.frame_at(-1.).is_err());let input=include_bytes!("../tests/fixtures/media-loop.gif");for n in [0,6,12,input.len()-1]{assert!(GifMedia::decode(&input[..n]).is_err());}let mut corrupt=input.to_vec();corrupt[0]=0;assert!(GifMedia::decode(&corrupt).is_err());}
}
