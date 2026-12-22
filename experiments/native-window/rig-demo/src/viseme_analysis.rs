//! Spectrum feature extraction and calibrated viseme matching, matching the
//! original frontend's 32-band math. No microphone or FFT is owned here.
pub const BANDS:usize=32;
pub type Spectrum=[f64;BANDS];
fn unit(mut v:Spectrum)->Spectrum {
    let norm=v.iter().map(|x|x*x).sum::<f64>().sqrt();
    if norm>1e-9 {for n in &mut v {*n/=norm;}}else{v.fill(0.);}v
}
fn band_weight(index:usize)->f64 {
    let hz=80.*(((index as f64+0.5)/BANDS as f64)*100f64.ln()).exp();
    if hz<150.||hz>4500.{0.3}else if hz<250.{0.3+(hz-150.)/100.*0.7}else if hz>3000.{1.-(hz-3000.)/1500.*0.7}else{1.}
}
/// Center the log-amplitude spectrum and apply the original formant weighting.
pub fn spectrum_shape(amplitudes:&Spectrum)->Result<Spectrum,String>{
    if amplitudes.iter().any(|v|!v.is_finite()||*v<0.){return Err("viseme: invalid spectrum".into());}
    let mut db=[0.;BANDS];let mut weighted=0.;let mut total=0.;
    for i in 0..BANDS {db[i]=20.*amplitudes[i].max(1e-7).log10();let w=band_weight(i);weighted+=db[i]*w;total+=w;}
    let mean=weighted/total;let mut result=[0.;BANDS];for i in 0..BANDS {result[i]=(db[i]-mean)*band_weight(i);}Ok(unit(result))
}
/// WebAudio float-frequency dB bins to the same 80Hz..8kHz log bands.
pub fn frequency_bands(db:&[f32],sample_rate:f64)->Result<Spectrum,String>{
    if db.is_empty()||!sample_rate.is_finite()||sample_rate<=0.||db.iter().any(|x|x.is_nan()||*x==f32::INFINITY){return Err("viseme: invalid FFT bins".into());}
    let mut sums=[0.;BANDS];let mut counts=[0usize;BANDS];let bin_hz=sample_rate/(2.*db.len() as f64);
    for (i,v) in db.iter().enumerate().skip(1) {let hz=i as f64*bin_hz;if !(80. ..8000.).contains(&hz){continue;}
        let band=(((hz/80.).ln()/100f64.ln())*BANDS as f64).floor() as usize;let band=band.min(BANDS-1);sums[band]+=10f64.powf(*v as f64/20.);counts[band]+=1;
    }
    for i in 0..BANDS {if counts[i]>0{sums[i]/=counts[i] as f64;}}spectrum_shape(&sums)
}
fn weights(templates:&[Spectrum])->Option<Spectrum>{
    if templates.len()<2{return None;}let mut mean=[0.;BANDS];let n=templates.len() as f64;
    for v in templates {for i in 0..BANDS {mean[i]+=v[i]/n;}}
    let mut deviation=[0.;BANDS];for v in templates {for i in 0..BANDS {deviation[i]+=(v[i]-mean[i]).powi(2)/n;}}
    for v in &mut deviation {*v=v.sqrt();}let max=deviation.iter().copied().fold(0.,f64::max);if max<=1e-6{return None;}
    for v in &mut deviation {*v=if *v>=max*0.3 {1./(0.2+*v/max)}else{0.};}Some(deviation)
}
fn weight(v:&Spectrum,weights:Option<&Spectrum>)->Spectrum{match weights {None=>*v,Some(w)=>{let mut a=[0.;BANDS];for i in 0..BANDS {a[i]=v[i]*w[i];}unit(a)}}}
pub struct VisemeAnalysis {entries:Vec<Vec<Spectrum>>,weights:Option<Spectrum>,gate:f64,contrast:f64}
impl VisemeAnalysis {
 pub fn new(entries:Vec<Vec<Spectrum>>,gate:f64,contrast:f64)->Result<Self,String>{
    if !gate.is_finite()||!contrast.is_finite()||entries.iter().flatten().flatten().any(|v|!v.is_finite()){return Err("viseme: invalid calibration".into());}
    let templates:Vec<_>=entries.iter().flatten().copied().collect();let weights=weights(&templates);
    Ok(Self{entries,weights,gate,contrast:contrast.clamp(1.,8.)})
 }
 /// Values are in configured entry order; optional normalization is applied
 /// after disabled channels are removed, as in composeValues.
 pub fn evaluate(&self,bands:&Spectrum,db:f64,enabled:&[bool],normalize:bool)->Result<Vec<f64>,String>{
    if bands.iter().any(|v|!v.is_finite())||!db.is_finite()||enabled.len()!=self.entries.len(){return Err("viseme: invalid frame".into());}
    let openness=((db-self.gate)/12.+0.5).clamp(0.,1.);let live=weight(bands,self.weights.as_ref());
    let mut result=Vec::with_capacity(self.entries.len());
    for (entry,on) in self.entries.iter().zip(enabled){
        if !on {result.push(0.);continue;}
        let mut best=0f64;for template in entry {let reference=weight(template,self.weights.as_ref());let dot=live.iter().zip(reference).map(|(a,b)|a*b).sum::<f64>();if dot>0.{best=best.max(dot.min(1.).powi(2));}}
        result.push(if best>0. {best.powf(self.contrast)*openness}else{0.});
    }
    if normalize {let sum: f64=result.iter().sum();if sum>1e-6 {for value in &mut result {*value/=sum;}}}Ok(result)
 }
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn frontend_shape_reference(){
    let mut amplitudes=[0.;BANDS];for (i,v) in amplitudes.iter_mut().enumerate(){*v=0.001+(i%7) as f64*0.002;}
    let s=spectrum_shape(&amplitudes).unwrap();for (i,want) in [(0,-0.13281306153152828),(7,-0.3975215431500291),(15,-0.1493609653104722),(31,0.02306484066071551)] {assert!((s[i]-want).abs()<1e-12);}
 }
 #[test] fn frontend_calibrated_similarity_reference(){
    let mut a=[0.;BANDS];let mut b=[0.;BANDS];for i in 0..BANDS {a[i]=(i as f64*0.4).sin();b[i]=(i as f64*0.3).cos();}let au=unit(a);let bu=unit(b);
    let mut raw=[0.;BANDS];for i in 0..BANDS {raw[i]=a[i]*0.8+b[i]*0.2;}let live=unit(raw);
    let model=VisemeAnalysis::new(vec![vec![au],vec![bu]],-50.,3.).unwrap();let v=model.evaluate(&live,-47.,&[true,true],false).unwrap();
    assert!((v[0]-0.6802577148312821).abs()<1e-12);assert!((v[1]-0.14946174448751928).abs()<1e-12);
    let normalized=model.evaluate(&live,-47.,&[false,true],true).unwrap();assert_eq!(normalized,[0.,1.]);
    assert_eq!(model.evaluate(&live,-80.,&[true,true],true).unwrap(),[0.,0.]);
 }
 #[test] fn silence_and_invalid_fft_input_are_distinct(){
    let silent=frequency_bands(&[f32::NEG_INFINITY;512],48000.).unwrap();assert!(silent.iter().all(|x|x.abs()<1e-12));
    assert!(frequency_bands(&[f32::NAN;512],48000.).is_err());
 }
}

/// Real 1024-sample Blackman FFT and WebAudio magnitude smoothing. One
/// instance is shared only by microphones with identical settings.
pub struct SpectrumAnalyzer {window:[f32;1024],smooth:[f32;512]}
impl Default for SpectrumAnalyzer {
 fn default()->Self {
    let mut window=[0.;1024];for (i,w) in window.iter_mut().enumerate(){let x=std::f64::consts::TAU*i as f64/1024.;*w=(0.42-0.5*x.cos()+0.08*(2.*x).cos()) as f32;}
    Self{window,smooth:[0.;512]}
 }
}
impl SpectrumAnalyzer {
 pub fn sample(&mut self,samples:&[f32],sample_rate:f64)->Result<Spectrum,String>{
    if samples.len()!=1024||samples.iter().any(|s|!s.is_finite())||!sample_rate.is_finite()||sample_rate<=0.{return Err("viseme: invalid audio window".into());}
    let mut input=[0.;1024];for i in 0..1024 {input[i]=samples[i]*self.window[i];}
    let bins=microfft::real::rfft_1024(&mut input);let mut next=[0.;512];let mut db=[f32::NEG_INFINITY;512];
    for i in 1..512 {let magnitude=(bins[i].re.hypot(bins[i].im))/1024.;next[i]=self.smooth[i]*0.35+magnitude*0.65;
        if !next[i].is_finite(){return Err("viseme: FFT overflow".into());}if next[i]>0.{db[i]=20.*next[i].log10();}}
    let bands=frequency_bands(&db,sample_rate)?;self.smooth=next;Ok(bands)
 }
}
#[cfg(test)] mod fft_tests {
 use super::*;
 #[test] fn real_fft_blackman_places_energy_at_expected_bin_and_smooths(){
    let mut analyzer=SpectrumAnalyzer::default();let mut input=[0f32;1024];for (i,x) in input.iter_mut().enumerate(){*x=(std::f32::consts::TAU*32.*i as f32/1024.).sin();}
    let bands=analyzer.sample(&input,48000.).unwrap();assert!(bands.iter().all(|v|v.is_finite()));
    let max=analyzer.smooth.iter().enumerate().max_by(|a,b|a.1.total_cmp(b.1)).unwrap();assert_eq!(max.0,32);assert!((*max.1-0.1365).abs()<1e-4);
    let before=analyzer.smooth[32];analyzer.sample(&[0.;1024],48000.).unwrap();assert!((analyzer.smooth[32]-before*0.35).abs()<1e-6);
 }
}
