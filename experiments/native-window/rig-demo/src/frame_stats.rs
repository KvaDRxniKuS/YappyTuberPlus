//! Per-view diagnostic counters. A successful present call is not a displayed frame.
use std::time::Duration;

#[derive(Debug, Clone, Copy)]
pub struct Report {pub presents_per_second:f64, pub mean_draw_ms:f64, pub max_draw_ms:f64, pub retries:u64}
#[derive(Default)]
pub struct FrameStats {start:Option<Duration>, successes:u64, retries:u64, total:Duration, max:Duration}
impl FrameStats {
    pub fn reset(&mut self) {*self=Self::default();}
    /// now is monotonic time in the caller's clock. A retry is not a present.
    pub fn record(&mut self, now:Duration, draw:Duration, presented:bool)->Option<Report> {
        let start=*self.start.get_or_insert(now);
        if now<start {self.reset(); self.start=Some(now);}
        if presented {self.successes=self.successes.saturating_add(1);self.total=self.total.saturating_add(draw);self.max=self.max.max(draw);}
        else {self.retries=self.retries.saturating_add(1);}
        let elapsed=now.saturating_sub(self.start.unwrap());
        if elapsed<Duration::from_secs(1) {return None;}
        let report=Report{presents_per_second:self.successes as f64/elapsed.as_secs_f64(),
            mean_draw_ms:if self.successes==0 {0.} else {self.total.as_secs_f64()*1000./self.successes as f64},
            max_draw_ms:self.max.as_secs_f64()*1000., retries:self.retries};
        self.reset();self.start=Some(now);Some(report)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn independent_windows_report_successful_calls_and_retries() {
        let mut a=FrameStats::default();let mut b=FrameStats::default();
        assert!(a.record(Duration::ZERO,Duration::from_millis(2),true).is_none());
        assert!(a.record(Duration::from_millis(500),Duration::from_millis(9),false).is_none());
        assert!(b.record(Duration::from_millis(100),Duration::from_millis(8),true).is_none());
        let r=a.record(Duration::from_secs(1),Duration::from_millis(4),true).unwrap();
        assert_eq!(r.presents_per_second,2.);assert_eq!(r.mean_draw_ms,3.);assert_eq!(r.max_draw_ms,4.);assert_eq!(r.retries,1);
        let r=b.record(Duration::from_millis(1100),Duration::from_millis(8),true).unwrap();assert_eq!(r.presents_per_second,2.);
        a.reset();assert!(a.record(Duration::from_secs(10),Duration::ZERO,true).is_none());
    }
    #[test] fn backward_time_restarts_window() {
        let mut a=FrameStats::default();a.record(Duration::from_secs(3),Duration::ZERO,true);
        assert!(a.record(Duration::from_secs(1),Duration::ZERO,false).is_none());
        let r=a.record(Duration::from_secs(2),Duration::ZERO,true).unwrap();assert_eq!(r.retries,1);assert_eq!(r.presents_per_second,1.);
    }
}

/// Mean duration of observed CPU-side API calls, not GPU time or vsync proof.
#[derive(Default)]
pub struct ApiTimings {acquire_total:f64,acquire_count:u64,present_total:f64,present_count:u64}
impl ApiTimings {
    pub fn reset(&mut self) {*self=Self::default();}
    pub fn record(&mut self,acquire_ms:f64,present_ms:f64) {
        if acquire_ms.is_finite() && acquire_ms>=0. {self.acquire_total+=acquire_ms;self.acquire_count+=1;}
        if present_ms.is_finite() && present_ms>=0. {self.present_total+=present_ms;self.present_count+=1;}
    }
    pub fn take(&mut self)->(Option<f64>,Option<f64>) {
        let a=(self.acquire_count>0).then(||self.acquire_total/self.acquire_count as f64);
        let p=(self.present_count>0).then(||self.present_total/self.present_count as f64);
        self.reset();(a,p)
    }
}
#[cfg(test)] mod api_tests {
    use super::*;
    #[test] fn missing_and_nonfinite_timings_do_not_pollute_means() {
        let mut a=ApiTimings::default();let mut b=ApiTimings::default();
        a.record(4.,-1.);a.record(6.,8.);a.record(f64::NAN,f64::INFINITY);
        b.record(1.,2.);assert_eq!(a.take(),(Some(5.),Some(8.)));assert_eq!(a.take(),(None,None));
        assert_eq!(b.take(),(Some(1.),Some(2.)));
    }
}
