//! Opt-in diagnostic records; never project data or screen/OBS capture.
use std::io::{self,Write};
use crate::frame_stats::Report;

pub struct CsvLog<W:Write> {writer:W}
impl<W:Write> CsvLog<W> {
    pub fn new(mut writer:W)->io::Result<Self> {
        writeln!(writer,"elapsed_seconds,window_id,present_calls_per_second,draw_wall_mean_ms,draw_wall_max_ms,acquire_retries")?;
        Ok(Self{writer})
    }
    pub fn sample(&mut self,elapsed:f64,window_id:u32,report:Report)->io::Result<()> {
        if !elapsed.is_finite() || elapsed<0. || !report.presents_per_second.is_finite() || !report.mean_draw_ms.is_finite() || !report.max_draw_ms.is_finite() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput,"non-finite diagnostic value"));
        }
        writeln!(self.writer,"{elapsed:.3},{window_id},{:.3},{:.3},{:.3},{}",report.presents_per_second,report.mean_draw_ms,report.max_draw_ms,report.retries)?;
        self.writer.flush()
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn samples_are_per_window_and_only_numeric() {
        let mut buf=Vec::new();{
            let mut log=CsvLog::new(&mut buf).unwrap();
            let r=Report{presents_per_second:59.5,mean_draw_ms:1.25,max_draw_ms:5.,retries:2};
            log.sample(1.2,11,r).unwrap();log.sample(1.3,12,r).unwrap();
            assert_eq!(log.sample(f64::NAN,12,r).unwrap_err().kind(),io::ErrorKind::InvalidInput);
        }
        let text=std::str::from_utf8(&buf).unwrap();let lines:Vec<_>=text.lines().collect();
        assert_eq!(lines.len(),3);assert_eq!(lines[1],"1.200,11,59.500,1.250,5.000,2");assert!(lines[2].starts_with("1.300,12,"));
    }
    #[test] fn propagates_io_errors() {
        struct Bad;impl Write for Bad {fn write(&mut self,_:&[u8])->io::Result<usize>{Err(io::ErrorKind::PermissionDenied.into())} fn flush(&mut self)->io::Result<()>{Ok(())}}
        assert_eq!(CsvLog::new(Bad).err().unwrap().kind(),io::ErrorKind::PermissionDenied);
    }
}
