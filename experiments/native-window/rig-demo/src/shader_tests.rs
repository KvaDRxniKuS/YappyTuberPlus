//! Validate the actual embedded project shader without requiring a GPU. This
//! checks WGSL syntax and semantics, not rendering or device interoperability.
#[test]
fn project_shader_parses_and_validates(){
    let source=include_str!("../../wgpu_surface.c");
    let function=source.split_once("static int create_project_pipeline(Gpu *g) {").expect("project pipeline").1;
    let code=function.split_once("const char *code=").expect("project shader declaration").1.split_once("WGPUShaderSourceWGSL wgsl=").expect("project shader end").0.trim().strip_suffix(';').expect("project shader terminator");
    let mut shader=String::new();for line in code.lines(){let line=line.trim();if line.is_empty(){continue;}let quoted=line.strip_prefix('"').and_then(|s|s.strip_suffix('"')).expect("plain C shader string");assert!(!quoted.contains('\\'),"unexpected C string escaping");shader.push_str(quoted);}
    let module=naga::front::wgsl::parse_str(&shader).unwrap_or_else(|e|panic!("project WGSL: {}",e.emit_to_string(&shader)));
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(),naga::valid::Capabilities::all()).validate(&module).expect("project WGSL validation");
}
