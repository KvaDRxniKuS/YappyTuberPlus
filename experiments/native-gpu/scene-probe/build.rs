use std::{env,path::PathBuf,process::Command};
fn run(c:&mut Command){let status=c.status().expect("failed to run native tool");assert!(status.success(),"native tool failed: {status}");}
fn main(){
 let sdk=PathBuf::from(env::var_os("WGPU_SDK").expect("set WGPU_SDK to the extracted wgpu-native v29 package"));
 let out=PathBuf::from(env::var_os("OUT_DIR").unwrap());let bridge=PathBuf::from("../offscreen_bridge.c");
 println!("cargo:rerun-if-changed={}",bridge.display());println!("cargo:rerun-if-env-changed=WGPU_SDK");
 run(Command::new("gcc").arg("-std=c11").arg("-O2").arg(format!("-I{}",sdk.join("include").display())).arg("-c").arg(bridge).arg("-o").arg(out.join("bridge.o")));
 run(Command::new("ar").arg("rcs").arg(out.join("libnative_gpu_scene_bridge.a")).arg(out.join("bridge.o")));
 println!("cargo:rustc-link-search=native={}",out.display());println!("cargo:rustc-link-search=native={}",sdk.join("lib").display());
 println!("cargo:rustc-link-lib=static=native_gpu_scene_bridge");println!("cargo:rustc-link-lib=dylib=wgpu_native");
}
