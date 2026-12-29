//! Bounded CPU alpha blur in *screen-pixel* space. This is a building block,
//! not wired into preview: each window has its own projection and the source
//! raster must include mask geometry outside the visible crop before blurring.
//! A finite Gaussian approximates Canvas filtering; exact browser and GPU
//! rasterization, quantization and color-space equivalence are not promised.
use crate::project_images::Image;

const MAX_BYTES:usize=64*1024*1024;
const MAX_TAPS:usize=193; // sigma <= 32, support of 3 sigma on each side
const MAX_WORK:usize=120_000_000;

/// Conservative kernel work for one mask; callers may sum this across a
/// batch to bound aggregate CPU time before starting any rasterization.
pub fn estimated_work(width:u32,height:u32,sigma:f64)->Result<usize,String>{
    if width==0||height==0||!sigma.is_finite()||!(0.0..=32.0).contains(&sigma){return Err("blur: invalid dimensions or radius".into());}
    let pixels=(width as usize).checked_mul(height as usize).filter(|n|n.checked_mul(4).is_some_and(|b|b<=MAX_BYTES)).ok_or("blur: image budget exceeded")?;
    let taps=if sigma==0. {1}else{(3.*sigma).ceil() as usize*2+1};
    pixels.checked_mul(taps).and_then(|n|n.checked_mul(if sigma==0. {1}else{2})).filter(|n|*n<=MAX_WORK).ok_or("blur: work budget exceeded".into())
}

/// Return a white premultiplied alpha mask. Pixels beyond the input extent are
/// transparent. Callers must provide adequate padding, not a prematurely
/// clipped scene-space mask. Does not mutate the input on any error.
pub fn gaussian_alpha(source:&Image,sigma:f64)->Result<Image,String>{
    let (w,h)=(source.width as usize,source.height as usize);
    let len=w.checked_mul(h).and_then(|n|n.checked_mul(4)).filter(|n|*n<=MAX_BYTES).ok_or("blur: image budget exceeded")?;
    if w==0||h==0||source.rgba.len()!=len||!sigma.is_finite()||!(0.0..=32.0).contains(&sigma){return Err("blur: invalid dimensions or radius".into());}
    if sigma==0. {return Ok(Image{width:source.width,height:source.height,rgba:source.rgba.clone()});}
    let radius=(3.*sigma).ceil() as usize;let taps=radius.checked_mul(2).and_then(|n|n.checked_add(1)).filter(|n|*n<=MAX_TAPS).ok_or("blur: radius budget exceeded")?;
    let pixels=w*h;if pixels.checked_mul(taps).and_then(|n|n.checked_mul(2)).is_none_or(|n|n>MAX_WORK){return Err("blur: work budget exceeded".into());}
    let mut kernel=Vec::new();kernel.try_reserve_exact(taps).map_err(|_|"blur: allocation failed")?;let mut sum=0.;
    for i in 0..taps {let x=i as f64-radius as f64;let weight=(-0.5*(x/sigma).powi(2)).exp();kernel.push(weight);sum+=weight;}
    for weight in &mut kernel{*weight/=sum;}
    let mut horizontal=Vec::new();horizontal.try_reserve_exact(pixels).map_err(|_|"blur: allocation failed")?;horizontal.resize(pixels,0f32);
    for y in 0..h {for x in 0..w {let mut value=0.;for (i,weight) in kernel.iter().enumerate(){let sx=x as isize+i as isize-radius as isize;if sx>=0 && sx<w as isize{value+=source.rgba[(y*w+sx as usize)*4+3] as f64*weight;}}horizontal[y*w+x]=value as f32;}}
    let mut rgba=Vec::new();rgba.try_reserve_exact(len).map_err(|_|"blur: allocation failed")?;
    for y in 0..h {for x in 0..w {let mut value=0.;for (i,weight) in kernel.iter().enumerate(){let sy=y as isize+i as isize-radius as isize;if sy>=0 && sy<h as isize{value+=horizontal[sy as usize*w+x] as f64*weight;}}let a=value.round().clamp(0.,255.) as u8;rgba.extend_from_slice(&[a,a,a,a]);}}
    Ok(Image{width:source.width,height:source.height,rgba})
}

/// Crop an already blurred padded mask back to its target region. Bounds and
/// allocation are checked before copying; the source is never modified.
pub fn crop(source:&Image,left:u32,top:u32,width:u32,height:u32)->Result<Image,String>{
    let (sw,sh)=(source.width as usize,source.height as usize);
    let expected=sw.checked_mul(sh).and_then(|n|n.checked_mul(4)).filter(|n|*n<=MAX_BYTES).ok_or("blur crop: invalid source")?;
    let (x,y,w,h)=(left as usize,top as usize,width as usize,height as usize);
    if source.rgba.len()!=expected || w==0 || h==0 || x.checked_add(w).is_none_or(|n|n>sw) || y.checked_add(h).is_none_or(|n|n>sh){return Err("blur crop: invalid bounds".into());}
    let len=w.checked_mul(h).and_then(|n|n.checked_mul(4)).filter(|n|*n<=MAX_BYTES).ok_or("blur crop: image budget exceeded")?;
    let mut rgba=Vec::new();rgba.try_reserve_exact(len).map_err(|_|"blur crop: allocation failed")?;
    for row in y..y+h {let start=(row*sw+x)*4;rgba.extend_from_slice(&source.rgba[start..start+w*4]);}
    Ok(Image{width,height,rgba})
}

#[cfg(test)] mod tests {
 use super::*;
 fn rectangle()->Image{let mut rgba=vec![0;80*48*4];for y in 4..36{for x in 10..30{let i=(y*80+x)*4;rgba[i..i+4].fill(255);}}Image{width:80,height:48,rgba}}
 #[test] fn approximates_the_recorded_chromium_edge(){
    // check-mask-browser-reference.mjs, Windows/Chromium, sigma=3 px.
    let output=gaussian_alpha(&rectangle(),3.).unwrap();let browser=[254i16,220,143,112,35,1];
    for (x,want) in [22,26,29,30,33,37].into_iter().zip(browser){let a=output.rgba[(20*80+x)*4+3] as i16;assert!((a-want).abs()<=7,"x={x}: {a} vs {want}");}
 }
 #[test] fn browser_reference_covers_radii_edges_transparency_and_impulse(){
    // The browser uses a different approximate blur implementation. This
    // bounds sampled alpha error; it is not a pixel-perfect parity claim.
    let cases:serde_json::Value=serde_json::from_slice(include_bytes!("../tests/fixtures/mask-blur-reference.json")).unwrap();let cases=cases.as_array().unwrap();assert_eq!(cases.len(),28);
    for case in cases {
        let rect=case["rect"].as_array().unwrap();let n=|i:usize|rect[i].as_u64().unwrap() as usize;let (x,y,w,h)=(n(0),n(1),n(2),n(3));let alpha=case["alpha"].as_u64().unwrap() as u8;let radius=case["radius"].as_f64().unwrap();
        let mut source=Image{width:80,height:80,rgba:vec![0;80*80*4]};for row in y..y+h{for column in x..x+w{source.rgba[(row*80+column)*4..(row*80+column)*4+4].fill(alpha);}}
        let out=gaussian_alpha(&source,radius).unwrap();let points=case["points"].as_array().unwrap();let expected=case["expected"].as_array().unwrap();assert_eq!(points.len(),expected.len());
        for (point,want) in points.iter().zip(expected){let point=point.as_array().unwrap();let x=point[0].as_u64().unwrap() as usize;let y=point[1].as_u64().unwrap() as usize;let actual=out.rgba[(y*80+x)*4+3] as i16;let want=want.as_u64().unwrap() as i16;let tolerance=if radius<=1. {2}else{14};assert!((actual-want).abs()<=tolerance,"{} radius {radius} at {x},{y}: {actual} vs {want}",case["name"]);}
    }
 }
 #[test] fn transparent_padding_and_zero_radius_are_well_defined(){
    let image=rectangle();let copy=gaussian_alpha(&image,0.).unwrap();assert_eq!(copy.rgba,image.rgba);let blurred=gaussian_alpha(&image,3.).unwrap();assert_eq!(blurred.rgba[3],0);for p in blurred.rgba.chunks_exact(4){assert_eq!(p,[p[3],p[3],p[3],p[3]]);}
 }
 #[test] fn rejects_invalid_inputs_before_allocating(){
    let image=rectangle();for radius in [-1.,f64::NAN,f64::INFINITY,33.]{assert!(gaussian_alpha(&image,radius).is_err());}assert!(gaussian_alpha(&Image{width:0,height:1,rgba:vec![]},1.).is_err());assert!(gaussian_alpha(&Image{width:2,height:2,rgba:vec![0;3]},1.).is_err());
 }
 #[test] fn work_estimate_rejects_over_budget_before_blur(){
    assert_eq!(estimated_work(10,10,0.).unwrap(),100);assert_eq!(estimated_work(10,10,1.).unwrap(),1400);assert!(estimated_work(8192,8192,1.).is_err());assert!(estimated_work(1,1,33.).is_err());assert!(estimated_work(0,1,0.).is_err());
 }
 #[test] fn crop_copies_exact_rows_and_rejects_invalid_bounds(){
    let image=rectangle();let cropped=crop(&image,8,3,25,35).unwrap();assert_eq!((cropped.width,cropped.height),(25,35));for y in 0..35usize{for x in 0..25usize{assert_eq!(&cropped.rgba[(y*25+x)*4..(y*25+x)*4+4],&image.rgba[((y+3)*80+x+8)*4..((y+3)*80+x+8)*4+4]);}}assert!(crop(&image,79,0,2,1).is_err());assert!(crop(&image,0,47,1,2).is_err());assert!(crop(&image,u32::MAX,0,2,1).is_err());assert!(crop(&image,0,0,0,1).is_err());
 }
 #[test] fn gaussian_impulse_is_symmetric_and_preserves_energy_away_from_edges(){
    let mut image=Image{width:41,height:41,rgba:vec![0;41*41*4]};let center=(20*41+20)*4;image.rgba[center..center+4].fill(255);let out=gaussian_alpha(&image,2.).unwrap();let a=|x:usize,y:usize|out.rgba[(y*41+x)*4+3];assert_eq!(a(18,20),a(22,20));assert_eq!(a(20,18),a(20,22));assert_eq!(a(18,20),a(20,18));let total:u32=out.rgba.chunks_exact(4).map(|p|p[3] as u32).sum();assert!((230..=280).contains(&total),"{total}");
 }
}
