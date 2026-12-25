import { readFileSync } from 'node:fs';

const base = new URL('../src-tauri/', import.meta.url);
const config = JSON.parse(readFileSync(new URL('tauri.conf.json', base), 'utf8'));
const icons = config.bundle.icon;
for (const name of icons) {
  const data = readFileSync(new URL(name, base));
  if (name.endsWith('.png')) {
    if (!data.subarray(0, 8).equals(Buffer.from([137,80,78,71,13,10,26,10])) ||
        data.toString('ascii', 12, 16) !== 'IHDR' ||
        data.readUInt32BE(16) !== data.readUInt32BE(20) ||
        data[24] !== 8 || data[25] !== 6) throw new Error(`Invalid RGBA PNG: ${name}`);
  } else if (name.endsWith('.ico')) {
    if (data.readUInt16LE(0) !== 0 || data.readUInt16LE(2) !== 1 || data.readUInt16LE(4) < 1)
      throw new Error(`Invalid ICO: ${name}`);
    const count = data.readUInt16LE(4);
    for (let i = 0; i < count; i++) {
      const entry = 6 + i * 16;
      if (entry + 16 > data.length || data.readUInt32LE(entry + 12) + data.readUInt32LE(entry + 8) > data.length)
        throw new Error(`Truncated ICO: ${name}`);
    }
  } else if (name.endsWith('.icns')) {
    if (data.toString('ascii', 0, 4) !== 'icns' || data.readUInt32BE(4) !== data.length)
      throw new Error(`Invalid ICNS: ${name}`);
    let offset = 8;
    while (offset < data.length) {
      if (offset + 8 > data.length) throw new Error(`Truncated ICNS: ${name}`);
      const size = data.readUInt32BE(offset + 4);
      if (size < 8 || offset + size > data.length) throw new Error(`Invalid ICNS chunk: ${name}`);
      offset += size;
    }
    if (offset !== data.length || offset === 8) throw new Error(`Empty ICNS: ${name}`);
  } else throw new Error(`Unexpected icon format: ${name}`);
  console.log(`OK ${name} (${data.length} bytes)`);
}
