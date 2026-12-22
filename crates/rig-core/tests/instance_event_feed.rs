//! Synthetic composition of two unintegrated experimental primitives.
//! It does not use the application scheduler, actual input providers or media.
use rig_core::{event_feed::{EventFeed,SourceId},instances::Instances,InputValues,RigPreset};
use serde_json::json;

fn value(n:f64)->InputValues {
    let mut inputs=InputValues::default();
    inputs.values.insert("mouse.left".into(),n);
    inputs
}
fn preset()->RigPreset {
    serde_json::from_value(json!({"objects":[{"id":"o","script":"x = a"}],
      "globals":"event click() { mouse.left.up }\non click {\n a = a + 1\n}"})).unwrap()
}
#[test]
fn independent_consumers_do_not_replay_paused_scalar_edges() {
    let mut rigs=Instances::new();let editor=rigs.create(preset()).unwrap();let scene=rigs.create(preset()).unwrap();
    rigs.play(editor).unwrap();rigs.play(scene).unwrap();
    let mut feed=EventFeed::new(SourceId(7),16,1024).unwrap();
    let mut editor_cursor=feed.subscribe_now();let mut scene_cursor=feed.subscribe_now();
    rigs.tick(editor,0.,value(0.)).unwrap();rigs.tick(scene,0.,value(0.)).unwrap();
    rigs.pause(editor).unwrap();
    for (time,state,expected) in [(0.1,1.,1.),(0.2,0.,1.),(0.3,1.,2.)] {
        feed.publish("mouse.left",if state==1. {b"1"} else {b"0"}).unwrap();
        let batch=feed.read(scene_cursor,1).unwrap();assert_eq!(batch.events.len(),1);scene_cursor=batch.cursor;
        assert_eq!(rigs.tick(scene,time,value(state)).unwrap().unwrap().globals["a"],expected);
    }
    // Refresh the latest continuous input while explicitly skipping historical events.
    editor_cursor=feed.skip_to_latest(editor_cursor).unwrap();rigs.play(editor).unwrap();
    let resumed=rigs.tick(editor,0.3,value(1.)).unwrap().unwrap();
    assert_eq!(resumed.globals["a"],0.);assert_eq!(resumed.dt,0.);
    assert!(feed.read(editor_cursor,4).unwrap().events.is_empty());
    for (time,state,editor_expected,scene_expected) in [(0.4,0.,0.,2.),(0.5,1.,1.,3.)] {
        feed.publish("mouse.left",if state==1. {b"1"} else {b"0"}).unwrap();
        let e=feed.read(editor_cursor,1).unwrap();assert_eq!(e.events.len(),1);editor_cursor=e.cursor;
        let s=feed.read(scene_cursor,1).unwrap();assert_eq!(s.events.len(),1);scene_cursor=s.cursor;
        assert_eq!(rigs.tick(editor,time,value(state)).unwrap().unwrap().globals["a"],editor_expected);
        assert_eq!(rigs.tick(scene,time,value(state)).unwrap().unwrap().globals["a"],scene_expected);
    }
    rigs.stop(editor).unwrap();
    rigs.tick(scene,0.6,value(0.)).unwrap();
    assert_eq!(rigs.tick(scene,0.7,value(1.)).unwrap().unwrap().globals["a"],4.);
    rigs.play(editor).unwrap();assert_eq!(rigs.tick(editor,0.7,value(0.)).unwrap().unwrap().time,0.);
}
