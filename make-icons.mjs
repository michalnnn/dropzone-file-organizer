import { deflateSync } from 'node:zlib';
import { copyFileSync, mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { spawnSync } from 'node:child_process';

const root = dirname(fileURLToPath(import.meta.url));
const out = join(root, 'src-tauri/icons');
mkdirSync(out, { recursive: true });
function crc32(data) {
  let c = 0xffffffff;
  for (const byte of data) {
    c ^= byte;
    for (let k = 0; k < 8; k++) c = (c >>> 1) ^ ((c & 1) ? 0xedb88320 : 0);
  }
  return (c ^ 0xffffffff) >>> 0;
}
function chunk(type, data) {
  const name = Buffer.from(type);
  const size = Buffer.alloc(4); size.writeUInt32BE(data.length);
  const crc = Buffer.alloc(4); crc.writeUInt32BE(crc32(Buffer.concat([name, data])));
  return Buffer.concat([size, name, data, crc]);
}
function png(n) {
  const pixels = Buffer.alloc((n * 4 + 1) * n);
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) {
    const u = x / n, v = y / n;
    const dx = Math.max(.19 - u, 0, u - .81), dy = Math.max(.19 - v, 0, v - .81);
    const inside = dx * dx + dy * dy < .19 ** 2;
    const diamond = Math.abs(u - .5) / .30 + Math.abs(v - .40) / .17;
    const lower = Math.abs(u - .5) / .30 + Math.abs(v - .55) / .17;
    const line = inside && ((diamond > .72 && diamond < 1.06) || (lower > .80 && lower < 1.08));
    const p = y * (n * 4 + 1) + 1 + x * 4;
    const color = line ? [20, 64, 46, 255] : [Math.round(143 - 53 * v), Math.round(242 - 30 * v), Math.round(192 - 28 * v), inside ? 255 : 0];
    pixels.set(color, p);
  }
  const header = Buffer.alloc(13); header.writeUInt32BE(n, 0); header.writeUInt32BE(n, 4); header[8] = 8; header[9] = 6;
  return Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]), chunk('IHDR', header), chunk('IDAT', deflateSync(pixels)), chunk('IEND', Buffer.alloc(0))]);
}
for (const [size, name] of [[32,'32x32.png'],[128,'128x128.png'],[256,'128x128@2x.png']]) writeFileSync(join(out, name), png(size));
const icon = png(256);
const ico = Buffer.alloc(22); ico.writeUInt16LE(1, 2); ico.writeUInt16LE(1, 4);
ico.writeUInt16LE(1, 10); ico.writeUInt16LE(32, 12); ico.writeUInt32LE(icon.length, 14); ico.writeUInt32LE(22, 18);
writeFileSync(join(out, 'icon.ico'), Buffer.concat([ico, icon]));

// Generate the macOS and high-resolution Linux icons from the same artwork.
const source = join(out, 'source.png');
writeFileSync(source, png(1024));
const scratchParent = join(root, 'src-tauri/target');
mkdirSync(scratchParent, { recursive: true });
const scratch = mkdtempSync(join(scratchParent, 'icon-generation-'));
try {
  const result = spawnSync(process.execPath, [
    join(root, 'node_modules/@tauri-apps/cli/tauri.js'), 'icon', source, '--output', scratch,
  ], { stdio: 'inherit' });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error('Tauri icon generation failed');
  for (const name of ['icon.icns', 'icon.png']) copyFileSync(join(scratch, name), join(out, name));
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
