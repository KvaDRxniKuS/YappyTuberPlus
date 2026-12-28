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
impl GifMedia {
 pub fn decode(bytes:&[u8])->Result<Self,String>{
  let(count,plays)=metadata(bytes)?;let mut decoder=image::codecs::gif::GifDecoder::new(Cursor::new(bytes)).map_err(|_|"GIF: invalid header")?;let(w,h)=decoder.dimensions();
  let pixels=(w as usize).checked_mul(h as usize).filter(|n|*n>0&&*n<=MAX_PIXELS).ok_or("GIF: image budget exceeded")?;let len=pixels.checked_mul(4).ok_or("GIF: image budget exceeded")?;
  if w>8192||h>8192||len.checked_mul(count).is_none_or(|n|n>MAX_RGBA){return Err("GIF: animation budget exceeded".into());}
  let mut limits=image::Limits::default();limits.max_image_width=Some(8192);limits.max_image_height=Some(8192);limits.max_alloc=Some(MAX_RGBA as u64);decoder.set_limits(limits).map_err(|_|"GIF: image budget exceeded")?;
  let mut frames=Vec::new();let mut ends=Vec::new();let mut total=0.;
  for frame in decoder.into_frames(){let frame=frame.map_err(|_|"GIF: invalid frame")?;let(n,d)=frame.delay().numer_denom_ms();if d==0{return Err("GIF: invalid delay".into());}let delay=n as f64/d as f64;
   // Blink uses 100 ms for GIF delays below 11 ms; longer delays are kept.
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
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn decoded_frames_and_infinite_timeline(){let gif=GifMedia::decode(include_bytes!("../tests/fixtures/media-loop.gif")).unwrap();assert_eq!(gif.frames.len(),2);assert_eq!(&gif.frames[0].rgba[..4],&[255,0,0,255]);assert_eq!(&gif.frames[1].rgba[..4],&[0,0,255,255]);for(t,expected)in [(0.,0),(149.,0),(150.,1),(399.,1),(400.,0),(550.,1)]{assert_eq!(gif.frame_at(t).unwrap(),expected);}}
 #[test] fn finite_loops_hold_the_last_frame(){let once=GifMedia::decode(include_bytes!("../tests/fixtures/media-once.gif")).unwrap();assert_eq!(once.frame_at(400.).unwrap(),1);let twice=GifMedia::decode(include_bytes!("../tests/fixtures/media-twice.gif")).unwrap();assert_eq!(twice.frame_at(400.).unwrap(),0);assert_eq!(twice.frame_at(800.).unwrap(),1);}
 #[test] fn short_delays_and_bad_data_fail_safely(){let gif=GifMedia::decode(include_bytes!("../tests/fixtures/media-short.gif")).unwrap();assert_eq!(gif.frame_at(99.).unwrap(),0);assert_eq!(gif.frame_at(100.).unwrap(),1);assert_eq!(gif.frame_at(200.).unwrap(),0);assert!(gif.frame_at(f64::NAN).is_err());assert!(gif.frame_at(-1.).is_err());let input=include_bytes!("../tests/fixtures/media-loop.gif");for n in [0,6,12,input.len()-1]{assert!(GifMedia::decode(&input[..n]).is_err());}let mut corrupt=input.to_vec();corrupt[0]=0;assert!(GifMedia::decode(&corrupt).is_err());}
}
