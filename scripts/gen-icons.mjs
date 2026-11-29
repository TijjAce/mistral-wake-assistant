// Génère les icônes de l'app (PNG, .ico, .icns) dans src-tauri/icons.
// Usage : node scripts/gen-icons.mjs
import { deflateSync } from "node:zlib";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const iconsDir = join(
  dirname(fileURLToPath(import.meta.url)),
  "..",
  "src-tauri",
  "icons",
);
mkdirSync(iconsDir, { recursive: true });

const CRC_TABLE = (() => {
  const t = new Int32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c;
  }
  return t;
})();

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) c = CRC_TABLE[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const out = Buffer.alloc(8 + data.length + 4);
  out.writeUInt32BE(data.length, 0);
  out.write(type, 4, "ascii");
  data.copy(out, 8);
  out.writeUInt32BE(crc32(out.subarray(4, 8 + data.length)), 8 + data.length);
  return out;
}

const lerp = (a, b, t) => Math.round(a + (b - a) * t);
const TOP = [255, 216, 0]; // #FFD800
const BOTTOM = [225, 5, 0]; // #E10500

function pixel(nx, ny) {
  const cx = nx - 0.5;
  const cy = ny - 0.5;
  // carré arrondi (SDF)
  const r = 0.14;
  const qx = Math.abs(cx) - (0.5 - r);
  const qy = Math.abs(cy) - (0.5 - r);
  const d = Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - r;
  if (d > 0.01) return [0, 0, 0, 0];
  const alpha = d < -0.01 ? 255 : Math.max(0, Math.min(255, Math.round(255 * (-d / 0.02 + 0.5) * 2)));
  const t = Math.min(1, Math.max(0, ny));
  let cr = lerp(TOP[0], BOTTOM[0], t);
  let cg = lerp(TOP[1], BOTTOM[1], t);
  let cb = lerp(TOP[2], BOTTOM[2], t);
  // glyphe micro en blanc
  const capsule = Math.abs(cx) <= 0.075 && cy >= -0.30 && cy <= -0.02;
  const arc =
    Math.hypot(cx, cy + 0.02) >= 0.13 &&
    Math.hypot(cx, cy + 0.02) <= 0.185 &&
    cy >= -0.02 &&
    cy <= 0.16;
  const stem = Math.abs(cx) <= 0.018 && cy >= 0.10 && cy <= 0.26;
  const base = Math.abs(cx) <= 0.11 && Math.abs(cy - 0.28) <= 0.018;
  if (capsule || arc || stem || base) {
    cr = 255;
    cg = 255;
    cb = 255;
  }
  return [cr, cg, cb, alpha];
}

function makePng(size) {
  const raw = Buffer.alloc((size * 4 + 1) * size);
  for (let y = 0; y < size; y++) {
    const row = y * (size * 4 + 1);
    raw[row] = 0;
    for (let x = 0; x < size; x++) {
      const [r, g, b, a] = pixel((x + 0.5) / size, (y + 0.5) / size);
      const o = row + 1 + x * 4;
      raw[o] = r;
      raw[o + 1] = g;
      raw[o + 2] = b;
      raw[o + 3] = a;
    }
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  const idat = deflateSync(raw, { level: 9 });
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr),
    chunk("IDAT", idat),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

function makeIco(pngBuf, size) {
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(1, 4);
  const entry = Buffer.alloc(16);
  entry[0] = size >= 256 ? 0 : size;
  entry[1] = size >= 256 ? 0 : size;
  entry.writeUInt16LE(1, 4);
  entry.writeUInt16LE(32, 6);
  entry.writeUInt32LE(pngBuf.length, 8);
  entry.writeUInt32LE(22, 12);
  return Buffer.concat([header, entry, pngBuf]);
}

function makeIcns(entries) {
  let len = 8;
  for (const e of entries) len += 8 + e.data.length;
  const head = Buffer.alloc(8);
  head.write("icns", 0, "ascii");
  head.writeUInt32BE(len, 4);
  const parts = [head];
  for (const e of entries) {
    const h = Buffer.alloc(8);
    h.write(e.type, 0, "ascii");
    h.writeUInt32BE(8 + e.data.length, 4);
    parts.push(h, e.data);
  }
  return Buffer.concat(parts);
}

const sizes = [32, 64, 128, 256, 512, 1024];
const pngs = new Map();
for (const s of sizes) pngs.set(s, makePng(s));

writeFileSync(join(iconsDir, "32x32.png"), pngs.get(32));
writeFileSync(join(iconsDir, "128x128.png"), pngs.get(128));
writeFileSync(join(iconsDir, "128x128@2x.png"), pngs.get(256));
writeFileSync(join(iconsDir, "256x256.png"), pngs.get(256));
writeFileSync(join(iconsDir, "512x512.png"), pngs.get(512));
writeFileSync(join(iconsDir, "icon.png"), pngs.get(512));
writeFileSync(join(iconsDir, "icon.ico"), makeIco(pngs.get(256), 256));
writeFileSync(
  join(iconsDir, "icon.icns"),
  makeIcns([
    { type: "ic11", data: pngs.get(32) },
    { type: "ic12", data: pngs.get(64) },
    { type: "ic07", data: pngs.get(128) },
    { type: "ic08", data: pngs.get(256) },
    { type: "ic13", data: pngs.get(256) },
    { type: "ic09", data: pngs.get(512) },
    { type: "ic14", data: pngs.get(512) },
    { type: "ic10", data: pngs.get(1024) },
  ]),
);
console.log("icônes générées dans", iconsDir);
