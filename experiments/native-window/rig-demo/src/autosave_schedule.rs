//! Autosave timing (stage 3 of the MVP plan). WebView offers 1, 3, 5, 10, 15,
//! 30 or 60 minutes, default 5. This module decides only WHEN an attempt is due;
//! it never writes files. The window turns autosave on or off with F4 (native
//! preferences); after one successful write it stops until the project is reopened.
pub const ALLOWED_MINUTES:[u32;7]=[1,3,5,10,15,30,60];
pub const DEFAULT_MINUTES:u32=5;

#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Schedule {interval_ms:u64,next_due_ms:u64,attempted_revision:Option<u64>}

impl Schedule {
    /// `None` for minutes outside the WebView list. The first attempt is due one
    /// interval after `now_ms` (milliseconds on the project clock).
    pub fn new(minutes:u32,now_ms:u64)->Option<Self> {
        if !ALLOWED_MINUTES.contains(&minutes) {return None;}
        let interval_ms=u64::from(minutes)*60_000;
        Some(Self{interval_ms,next_due_ms:now_ms.saturating_add(interval_ms),attempted_revision:None})
    }
    /// True when an attempt should run now. The clock always advances once due,
    /// so a failed attempt waits for the next interval. The same project revision
    /// is never retried. `dirty` is evaluated only when the schedule is due.
    pub fn tick(&mut self,now_ms:u64,revision:u64,dirty:impl FnOnce()->bool)->bool {
        if now_ms<self.next_due_ms {return false;}
        self.next_due_ms=now_ms.saturating_add(self.interval_ms);
        if self.attempted_revision==Some(revision)||!dirty() {return false;}
        self.attempted_revision=Some(revision);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    #[test] fn only_webview_intervals_are_accepted(){
        assert!(Schedule::new(0,0).is_none());assert!(Schedule::new(2,0).is_none());assert!(Schedule::new(61,0).is_none());
        assert_eq!(Schedule::new(DEFAULT_MINUTES,0).unwrap().interval_ms,300_000);
    }
    #[test] fn attempts_only_when_due_and_dirty(){
        let mut s=Schedule::new(1,1_000).unwrap();
        let calls=Cell::new(0);
        let dirty=||{calls.set(calls.get()+1);true};
        assert!(!s.tick(60_999,1,dirty));assert_eq!(calls.get(),0,"dirty is not evaluated before the due time");
        assert!(s.tick(61_000,1,dirty));assert_eq!(calls.get(),1);
        assert!(!s.tick(90_000,1,dirty),"the next attempt waits a full interval");
        assert!(!s.tick(121_000,1,||false),"clean projects are not written");
    }
    #[test] fn failed_or_clean_attempts_do_not_repeat_the_same_revision(){
        let mut s=Schedule::new(1,0).unwrap();
        assert!(s.tick(60_000,7,||true));
        // Same revision after another interval: no retry storm after a failure.
        assert!(!s.tick(120_000,7,||true));
        // A new edit (new revision) is attempted again.
        assert!(s.tick(180_000,8,||true));
    }
}
