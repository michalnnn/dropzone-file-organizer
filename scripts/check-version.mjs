import { readFileSync } from 'node:fs';

const read = path => readFileSync(new URL('../' + path, import.meta.url), 'utf8');
const packageVersion = JSON.parse(read('package.json')).version;
const tauriVersion = JSON.parse(read('src-tauri/tauri.conf.json')).version;
const cargoPackage = read('src-tauri/Cargo.toml').split(/^\[package\]\s*$/m)[1]?.split(/^\[/m)[0];
const cargoVersion = cargoPackage?.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
if (!packageVersion || packageVersion !== tauriVersion || packageVersion !== cargoVersion) {
  throw new Error(`Version mismatch: package=${packageVersion}, Tauri=${tauriVersion}, Cargo=${cargoVersion}`);
}
const tag = process.argv[2];
if (tag && tag !== `v${packageVersion}`) throw new Error(`Tag ${tag} must match v${packageVersion}`);
console.log(`Version ${packageVersion}${tag ? ` matches ${tag}` : ''}`);
