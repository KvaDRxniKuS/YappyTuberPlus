import {test,expect} from '@playwright/test';
import {readFileSync} from 'node:fs';

test('Tauri Rust and JavaScript dependencies stay on compatible minor releases',()=>{
 const pkg=JSON.parse(readFileSync('package.json','utf8'));
 const lock=JSON.parse(readFileSync('package-lock.json','utf8'));
 const cargo=readFileSync('src-tauri/Cargo.toml','utf8');
 for(const [crate,npm] of [['tauri','@tauri-apps/api'],['tauri-plugin-dialog','@tauri-apps/plugin-dialog']]){
  const rust=new RegExp(`^${crate} = (?:\\{ version = )?"(~\\d+\\.\\d+\\.\\d+)"`,'m').exec(cargo)?.[1];
  const js=pkg.dependencies[npm];
  expect(rust,`${crate} must constrain Cargo to one minor release`).toBeTruthy();
  expect(js).toMatch(/^~\d+\.\d+\.\d+$/);
  const minor=(version:string)=>version.replace(/^~/,'').split('.').slice(0,2).join('.');
  expect(minor(rust!)).toBe(minor(js));
  expect(minor(lock.packages[`node_modules/${npm}`].version)).toBe(minor(js));
 }
});
