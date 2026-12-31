//! A deliberately tiny synthetic rig, not an existing project loader.
pub mod text;
pub mod wrapped_text;
pub mod ordinary_field;
pub mod frame_stats;
pub mod diagnostic_log;
pub mod project_inspect;
pub mod project_images;
pub mod static_project;
pub mod static_masks;
pub mod mask_blur;
pub mod mask_mesh_geometry;
pub mod mask_mesh_raster;
pub mod window_masks;
pub(crate) mod mesh_mask_cpu_scene;
pub mod window_gpu_payload;
pub mod window_playback;
pub mod gif_media;
pub mod gif_bindings;
pub mod gif_scene;
pub mod shape_content;
#[cfg(test)] mod shader_tests;
pub mod fixture_preview;
pub mod fixture_motion;
pub mod project_motion;
pub mod project_playback;
pub mod art_states;
pub mod animated_meshes;
pub mod inherited_deform;
pub mod frame_transform;
pub mod animated_scene;
pub mod animated_order;
pub mod animated_masks;
pub mod module_physics;
pub mod module_pulse;
pub mod mouse_input;
pub mod blink_input;
pub mod manual_input;
pub mod audio_level;
pub mod loudness_input;
pub mod viseme_analysis;
pub mod viseme_input;
pub mod vtube_input;
pub mod vtube_udp;
pub mod twitch_events;
pub mod twitch_plan;
pub mod twitch_device_flow;
pub mod twitch_notifications;
pub mod twitch_http;
pub mod twitch_socket;
pub mod twitch_worker;
pub mod playback_diagnostics;
pub mod preview_source;
pub mod preview_visibility;
pub mod preview_hit;
pub mod object_tree;
pub mod project_properties;
pub mod inspector_edit;
pub mod parameter_search;
pub mod parameter_picker;
pub mod inspector_catalog;
pub mod inspector_module_inputs;
pub mod draft_preview;
pub mod draft_export;
pub mod draft_asset_inventory;
pub mod draft_sidecar_snapshot;
pub mod draft_copy_create;
pub mod draft_overwrite_save;
pub mod draft_copy_session;
pub mod draft_rig_bridge;
pub mod draft_scene_stage;
pub mod draft_selection_history;
pub mod draft_binding_compile;
pub mod draft_gpu_payload;
pub mod draft_gpu_transaction;
pub mod selection_frame;
pub mod mesh_view;
pub mod autosave_schedule;
pub mod native_preferences;
#[cfg(test)]
mod acceptance_flow;
use rig_core::{instances::{InstanceId,Instances},InputValues,RigPreset};

pub struct Demo {instances:Instances,id:InstanceId}
impl Demo {
    pub fn new()->Result<Self,String> {
        let preset:RigPreset=serde_json::from_str(r#"{"objects":[{"id":"demo","script":"x = sin(time * 2) * 20"}]}"#).map_err(|e|e.to_string())?;
        let mut instances=Instances::new();
        let id=instances.create(preset).map_err(|e|format!("{e:?}"))?;
        instances.play(id).map_err(|e|format!("{e:?}"))?;
        Ok(Self{instances,id})
    }
    pub fn pause(&mut self)->Result<(),String> {self.instances.pause(self.id).map_err(|e|format!("{e:?}"))}
    pub fn play(&mut self)->Result<(),String> {self.instances.play(self.id).map_err(|e|format!("{e:?}"))}
    pub fn tick(&mut self,now:f64)->Result<f32,String> {
        let frame=self.instances.tick(self.id,now,InputValues::default()).map_err(|e|format!("{e:?}"))?
            .ok_or("demo rig unexpectedly stopped")?;
        let x=*frame.objects.get("demo").and_then(|v|v.get("x")).ok_or("demo pose missing x")?;
        if !x.is_finite() || x.abs()>20.001 {return Err("demo pose out of range".into());}
        Ok(x as f32)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn actual_rig_script_animates_and_rejects_backwards_time() {
        let mut demo=Demo::new().unwrap();
        let first=demo.tick(0.).unwrap();let second=demo.tick(std::f64::consts::FRAC_PI_4).unwrap();
        assert!(first.abs()<1e-6);assert!((second-20.).abs()<1e-4);
        assert!(demo.tick(0.1).is_err());
        demo.pause().unwrap();demo.play().unwrap();
        assert!((demo.tick(10.).unwrap()-second).abs()<1e-4);
        assert!(demo.tick(11.).unwrap()<second);
    }
}
