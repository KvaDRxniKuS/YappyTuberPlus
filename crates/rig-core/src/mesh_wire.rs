//! Experimental in-memory binary frame encoder; no application IPC is wired up.
//! Static mesh topology, UV and object identity belong to a separately verified
//! scene manifest. A frame is only valid for the exact matching scene revision.
use crate::Vec2;

/// YMF1, 16-byte session id, little endian u64 scene revision, u64 frame sequence (>0), u32 mesh count, then for every
/// manifest entry: u32 vertex count and x/y IEEE-754 f64 pairs in mesh order.
/// This is a full snapshot, not a delta. Missing meshes are never implied.
pub fn encode_mesh_frame(session:&[u8;16], revision: u64, sequence:u64, meshes: &[&[Vec2]]) -> Result<Vec<u8>, String> {
    if sequence==0{return Err("frame sequence must be positive".into());}
    let count=u32::try_from(meshes.len()).map_err(|_| "mesh count is not representable")?;
    let mut size=40usize;
    for mesh in meshes {
        u32::try_from(mesh.len()).map_err(|_| "vertex count is not representable")?;
        size=size.checked_add(4).and_then(|v|mesh.len().checked_mul(16).and_then(|n|v.checked_add(n))).ok_or("mesh frame size overflow")?;
        if mesh.iter().any(|p|!p.x.is_finite()||!p.y.is_finite()) {return Err("non-finite frame vertex".into());}
    }
    let mut out=Vec::new();out.try_reserve_exact(size).map_err(|_|"cannot allocate mesh frame")?;
    out.extend_from_slice(b"YMF1");out.extend_from_slice(session);out.extend_from_slice(&revision.to_le_bytes());out.extend_from_slice(&sequence.to_le_bytes());out.extend_from_slice(&count.to_le_bytes());
    for mesh in meshes {
        out.extend_from_slice(&(mesh.len() as u32).to_le_bytes());
        for p in *mesh {out.extend_from_slice(&p.x.to_le_bytes());out.extend_from_slice(&p.y.to_le_bytes());}
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    #[derive(Deserialize)]
    struct Fixture {session:[u8;16], revision:u64, sequence:u64, meshes:Vec<Vec<Vec2>>, hex:String}
    fn fixture()->Fixture {serde_json::from_str(include_str!("../../../tests/fixtures/native-mesh-wire.json")).unwrap()}
    #[test]
    fn native_mesh_wire_shared_fixture() {
        let fixture=fixture();let meshes:Vec<&[Vec2]>=fixture.meshes.iter().map(Vec::as_slice).collect();
        let bytes=encode_mesh_frame(&fixture.session,fixture.revision,fixture.sequence,&meshes).unwrap();
        let hex=bytes.iter().map(|byte|format!("{byte:02x}")).collect::<String>();assert_eq!(hex,fixture.hex);
    }
    #[test]
    fn native_mesh_wire_empty_and_nonfinite() {
        assert!(encode_mesh_frame(&[0;16],0,0,&[]).is_err());
        let empty=encode_mesh_frame(&[0;16],0,1,&[]).unwrap();assert_eq!(empty.len(),40);
        let points=[Vec2{x:f64::NAN,y:0.0}];assert!(encode_mesh_frame(&[0;16],0,1,&[&points]).is_err());
        let points=[Vec2{x:0.0,y:f64::INFINITY}];assert!(encode_mesh_frame(&[0;16],0,1,&[&points]).is_err());
    }
    #[test]
    fn native_mesh_wire_large_scene_has_no_fixed_object_limit() {
        let points=[Vec2{x:1.0,y:-2.0}];let meshes=vec![&points[..];1500];let encoded=encode_mesh_frame(&[0;16],7,1,&meshes).unwrap();
        assert_eq!(encoded.len(),40+1500*(4+16));assert_eq!(u32::from_le_bytes(encoded[36..40].try_into().unwrap()),1500);
    }
}
