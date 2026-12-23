// Makes icon.ico, icon.icns and the logos of the MSIX (msix/) from icon.svg.
// Only needed when the drawing changes:
// `cargo install resvg && node crates/ramal/icons/build.mjs`.
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const here = import.meta.dirname;
const tmp = mkdtempSync(join(tmpdir(), "ramal-icon-"));

function png(size) {
  const out = join(tmp, `${size}.png`);
  execFileSync("resvg", ["-w", `${size}`, "-h", `${size}`, join(here, "icon.svg"), out]);
  return readFileSync(out);
}

function ico(sizes) {
  const images = sizes.map(png);
  const head = Buffer.alloc(6 + 16 * sizes.length);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(sizes.length, 4);
  let offset = head.length;
  sizes.forEach((size, i) => {
    const at = 6 + 16 * i;
    head.writeUInt8(size % 256, at);
    head.writeUInt8(size % 256, at + 1);
    head.writeUInt16LE(1, at + 4);
    head.writeUInt16LE(32, at + 6);
    head.writeUInt32LE(images[i].length, at + 8);
    head.writeUInt32LE(offset, at + 12);
    offset += images[i].length;
  });
  return Buffer.concat([head, ...images]);
}

function icns(types) {
  const parts = types.map(([type, size]) => {
    const image = png(size);
    const head = Buffer.alloc(8);
    head.write(type, "latin1");
    head.writeUInt32BE(image.length + 8, 4);
    return Buffer.concat([head, image]);
  });
  const body = Buffer.concat(parts);
  const head = Buffer.alloc(8);
  head.write("icns", "latin1");
  head.writeUInt32BE(body.length + 8, 4);
  return Buffer.concat([head, body]);
}

writeFileSync(join(here, "icon.ico"), ico([16, 24, 32, 48, 64, 256]));
writeFileSync(
  join(here, "icon.icns"),
  icns([
    ["ic11", 32],
    ["ic12", 64],
    ["ic07", 128],
    ["ic13", 256],
    ["ic08", 256],
    ["ic14", 512],
    ["ic09", 512],
    ["ic10", 1024],
  ]),
);

// The logos of msix/AppxManifest.xml, at 100 % scale.
mkdirSync(join(here, "msix"), { recursive: true });
for (const [name, size] of [
  ["Square150x150Logo", 150],
  ["Square44x44Logo", 44],
  ["StoreLogo", 50],
]) {
  writeFileSync(join(here, "msix", `${name}.png`), png(size));
}

rmSync(tmp, { recursive: true });
