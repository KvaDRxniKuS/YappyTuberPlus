//! Experimental bounded fan-out for external events; not wired to modules.
//!
//! Each consumer owns a cursor. Paused consumers can skip to the newest event
//! on resume; no queue is silently replayed. The owner must allocate a fresh
//! source ID each time a feed is recreated and must not reuse one for a new feed.
//! This does not store latest scalar/text values, talk to devices, or change the
//! current runtime's marks semantics. Limits are transport budgets, not limits
//! on models, layers or modules.
use std::{collections::VecDeque, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceId(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor { source: SourceId, seen: u64 }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event { pub sequence: u64, pub name: Arc<str>, pub payload: Arc<[u8]> }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batch { pub events: Vec<Event>, pub cursor: Cursor }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidBudget,
    InvalidLimit,
    EmptyName,
    TooLarge,
    SequenceExhausted,
    WrongSource,
    CursorAhead,
    /// Caller must decide whether to resubscribe; no unseen event is skipped silently.
    Gap { missed: u64 },
}

pub struct EventFeed {
    source: SourceId,
    latest: u64,
    count_budget: usize,
    bytes_budget: usize,
    bytes: usize,
    events: VecDeque<Event>,
}

impl EventFeed {
    /// `bytes_budget` counts UTF-8 name and payload bytes, not allocator/Arc
    /// overhead or outstanding snapshots; `count_budget` bounds queued entries.
    pub fn new(source: SourceId, count_budget: usize, bytes_budget: usize) -> Result<Self, Error> {
        if count_budget==0 || bytes_budget==0 { return Err(Error::InvalidBudget); }
        Ok(Self{source,latest:0,count_budget,bytes_budget,bytes:0,events:VecDeque::new()})
    }
    /// Subscribes to future events only, never the backlog.
    pub fn subscribe_now(&self) -> Cursor { Cursor {source:self.source,seen:self.latest} }
    pub fn queued(&self) -> (usize,usize) { (self.events.len(),self.bytes) }
    pub fn publish(&mut self, name: &str, payload: &[u8]) -> Result<u64, Error> {
        if name.is_empty() { return Err(Error::EmptyName); }
        let size=name.len().checked_add(payload.len()).ok_or(Error::TooLarge)?;
        if size>self.bytes_budget { return Err(Error::TooLarge); }
        let next=self.latest.checked_add(1).ok_or(Error::SequenceExhausted)?;
        while self.events.len()>=self.count_budget || self.bytes>self.bytes_budget-size {
            let old=self.events.pop_front().expect("nonempty queue when budget exceeded");
            self.bytes-=old.name.len()+old.payload.len();
        }
        self.events.push_back(Event {sequence:next,name:Arc::from(name),payload:Arc::from(payload)});
        self.bytes+=size;self.latest=next;
        Ok(next)
    }
    fn validate(&self, cursor: Cursor) -> Result<(), Error> {
        if cursor.source!=self.source { return Err(Error::WrongSource); }
        if cursor.seen>self.latest { return Err(Error::CursorAhead); }
        Ok(())
    }
    /// After a pause, explicitly discard anything published before this call.
    pub fn skip_to_latest(&self, cursor: Cursor) -> Result<Cursor, Error> {
        self.validate(cursor)?;
        Ok(self.subscribe_now())
    }
    pub fn read(&self, cursor: Cursor, limit: usize) -> Result<Batch, Error> {
        self.validate(cursor)?;
        if limit==0 { return Err(Error::InvalidLimit); }
        if let Some(first)=self.events.front() {
            let missed=first.sequence.saturating_sub(cursor.seen).saturating_sub(1);
            if missed>0 { return Err(Error::Gap{missed}); }
        }
        let events:Vec<_>=self.events.iter().filter(|e|e.sequence>cursor.seen).take(limit).cloned().collect();
        let seen=events.last().map(|e|e.sequence).unwrap_or(cursor.seen);
        Ok(Batch{events,cursor:Cursor{source:self.source,seen}})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn consumers_progress_independently_and_resume_skips_only_its_backlog() {
        let mut f=EventFeed::new(SourceId(1),8,100).unwrap();let a=f.subscribe_now();let b=f.subscribe_now();
        f.publish("chat",b"first").unwrap();f.publish("chat",b"second").unwrap();
        let first=f.read(a,1).unwrap();assert_eq!(first.events[0].sequence,1);
        let second=f.read(first.cursor,1).unwrap();assert_eq!(second.events[0].sequence,2);
        let resumed=f.skip_to_latest(b).unwrap();assert!(f.read(resumed,10).unwrap().events.is_empty());
        f.publish("chat",b"third").unwrap();assert_eq!(f.read(resumed,10).unwrap().events[0].sequence,3);
        assert_eq!(f.read(second.cursor,10).unwrap().events[0].sequence,3);
    }
    #[test]
    fn count_and_byte_eviction_signal_gap_without_mutating_cursor() {
        let mut f=EventFeed::new(SourceId(1),2,6).unwrap();let start=f.subscribe_now();
        f.publish("x",b"1").unwrap();f.publish("x",b"2").unwrap();f.publish("x",b"3").unwrap();
        assert_eq!(f.queued(),(2,4));assert_eq!(f.read(start,2),Err(Error::Gap{missed:1}));
        assert_eq!(f.read(start,2),Err(Error::Gap{missed:1}));
        let now=f.skip_to_latest(start).unwrap();f.publish("long",b"12").unwrap();
        assert_eq!(f.queued(),(1,6));assert_eq!(f.read(now,3).unwrap().events[0].name.as_ref(),"long");
    }
    #[test]
    fn rejects_invalid_publish_without_evicting_or_advancing() {
        let mut f=EventFeed::new(SourceId(1),1,4).unwrap();let c=f.subscribe_now();f.publish("a",b"b").unwrap();
        assert_eq!(f.publish("",b"x"),Err(Error::EmptyName));assert_eq!(f.publish("long",b"x"),Err(Error::TooLarge));
        assert_eq!(f.queued(),(1,2));assert_eq!(f.read(c,1).unwrap().events[0].sequence,1);
        f.latest=u64::MAX;assert_eq!(f.publish("x",b""),Err(Error::SequenceExhausted));assert_eq!(f.queued(),(1,2));
    }
    #[test]
    fn stale_and_future_cursors_are_rejected() {
        let f=EventFeed::new(SourceId(2),2,4).unwrap();
        let wrong=Cursor{source:SourceId(1),seen:0};let future=Cursor{source:SourceId(2),seen:1};
        assert_eq!(f.read(wrong,1),Err(Error::WrongSource));assert_eq!(f.skip_to_latest(wrong),Err(Error::WrongSource));
        assert_eq!(f.read(future,1),Err(Error::CursorAhead));assert_eq!(f.read(f.subscribe_now(),0),Err(Error::InvalidLimit));
        assert!(matches!(EventFeed::new(SourceId(1),0,10),Err(Error::InvalidBudget)));
    }
    #[test]
    fn delivered_events_remain_owned_after_eviction() {
        let mut f=EventFeed::new(SourceId(1),1,16).unwrap();let c=f.subscribe_now();
        f.publish("m",b"data").unwrap();let batch=f.read(c,1).unwrap();
        f.publish("m",b"other").unwrap();assert_eq!(batch.events[0].payload.as_ref(),b"data");
        assert_eq!(f.read(batch.cursor,1).unwrap().events[0].payload.as_ref(),b"other");
    }
}
