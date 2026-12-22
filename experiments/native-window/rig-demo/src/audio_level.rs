//! Level analysis matching the original WebAudio loudness module.
//! Audio capture/device selection are deliberately owned by the host, not here.
#[derive(Clone, Copy, Debug)]
pub struct Settings {pub gain:f64,pub threshold:f64,pub attack_ms:f64,pub release_ms:f64}
impl Default for Settings {fn default()->Self {Self{gain:1.,threshold:-43.,attack_ms:70.,release_ms:220.}}}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Level {pub speak:f64,pub loudness:f64,pub db:f64,pub talking:f64}
pub struct LevelAnalyzer {settings:Settings,last_speak:f64,last_time:f64}
impl LevelAnalyzer {
    pub fn new(settings:Settings,start_seconds:f64)->Result<Self,String> {
        if !start_seconds.is_finite() || [settings.gain,settings.threshold,settings.attack_ms,settings.release_ms].iter().any(|x|!x.is_finite()) {return Err("audio: nonfinite configuration or time".into());}
        Ok(Self{settings,last_speak:0.,last_time:start_seconds})
    }
    /// A mono time-domain snapshot; no device or thread is accessed here.
    /// Errors leave smoothing and time unchanged.
    pub fn sample(&mut self,samples:&[f32],now:f64)->Result<Level,String> {
        if !now.is_finite() || now<self.last_time || samples.is_empty() || samples.iter().any(|s|!s.is_finite()) {return Err("audio: invalid samples or time".into());}
        let (sum,peak)=samples.iter().fold((0f64,0f64),|(sum,peak),x|{let x=*x as f64;(sum+x*x,peak.max(x.abs()))});
        let gain=self.settings.gain.clamp(0.1,8.);let rms=(sum/samples.len() as f64).sqrt()*gain;
        let db=if rms>0.000001 {(20.*rms.log10()).max(-80.)}else{-80.};
        let target=((db+52.)/34.).clamp(0.,1.);let step=(now-self.last_time).clamp(0.005,0.25);
        let ms=if target>self.last_speak {self.settings.attack_ms}else{self.settings.release_ms}.clamp(0.,2000.);
        let alpha=if ms==0. {1.}else{1.-(-step/(ms/1000.)).exp()};
        let speak=self.last_speak+(target-self.last_speak)*alpha;
        self.last_speak=speak;self.last_time=now;
        Ok(Level{speak,loudness:(peak*gain).clamp(0.,1.),db,talking:if db>self.settings.threshold {1.}else{0.}})
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn levels_and_smoothing_match_reference() {
        let mut a=LevelAnalyzer::new(Settings::default(),0.).unwrap();let silence=a.sample(&[0.;1024],0.04).unwrap();assert_eq!(silence,Level{speak:0.,loudness:0.,db:-80.,talking:0.});
        let f=a.sample(&[0.1;1024],0.08).unwrap();assert!((f.db+20.).abs()<1e-6);assert!((f.loudness-0.1).abs()<1e-6);assert_eq!(f.talking,1.);
        assert!((f.speak-(32./34.)*(1.-(-0.04f64/0.07).exp())).abs()<1e-6);
        let quiet=a.sample(&[0.;1024],0.12).unwrap();assert!((quiet.speak-f.speak*(-0.04f64/0.22).exp()).abs()<1e-6);assert_eq!(quiet.talking,0.);
    }
    #[test] fn invalid_samples_do_not_mutate_state() {
        let mut a=LevelAnalyzer::new(Settings{attack_ms:0.,..Settings::default()},0.).unwrap();assert!(a.sample(&[f32::NAN],1.).is_err());assert!(a.sample(&[],1.).is_err());
        let f=a.sample(&[1.],0.04).unwrap();assert_eq!(f.speak,1.);assert!(a.sample(&[1.],0.03).is_err());
    }
}
