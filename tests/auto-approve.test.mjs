// Izin otomatis: hal yang tidak terlihat oleh tes Rust di autoapprove.rs.
// Jalankan: node tests/auto-approve.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (rel) => readFileSync(join(root, rel), "utf8");
const rust = read("src-tauri/core/src/autoapprove.rs");
const lib = read("src-tauri/src/lib.rs");
const types = read("src/api/types.ts");
const quoted = (text) => [...text.matchAll(/"([^"]+)"/g)].map((m) => m[1]).sort();

// Jenis kartu di UI sama dengan di kode inti.
assert.deepEqual(
  quoted(types.split("export type CardCategory =")[1].split(";")[0]),
  quoted(rust.split("pub const CATEGORIES: &[&str] = &[")[1].split("];")[0]),
);

// Bawaan mati, cadangan tidak bisa menyalakannya, peringatan wajib.
assert.match(read("src-tauri/src/store.rs"), /#\[serde\(default\)\]\s*\n\s*pub auto_approve/);
assert.match(read("src-tauri/src/backup.rs"), /auto_approve\)\.sanitized\(true\)/);
assert.match(lib, /auto-approve-warning-required/);

// Jendela login tidak punya jalur sinyal.
assert.match(lib, /radar::is_signal\(url\)\s*\|\|\s*autoapprove::is_signal\(url\)/);

// Skrip halaman hanya mencari kartu. Aturan percaya tidak boleh punya salinan
// di sana, dan tombol izin permanen tidak pernah dipilih.
const page = rust.split('const PAGE_CORE: &str = r#"')[1].split('"#;')[0];
assert.doesNotMatch(page, /checkout|password|trusted/);
const pattern = (name) => new RegExp(page.match(new RegExp(`var ${name} = /(.+)/;`))[1]);
const [ALLOW, DENY, LASTING] = ["ALLOW", "DENY", "LASTING"].map(pattern);
for (const label of ["always allow", "allow always", "allow for this session", "allow all", "selalu izinkan"])
  assert.match(label, LASTING);
for (const label of ["allow", "allow once", "approve", "izinkan", "izinkan sekali"]) {
  assert.match(label, ALLOW);
  assert.doesNotMatch(label, LASTING);
}
for (const label of ["deny", "don't allow", "don’t allow", "tolak", "jangan izinkan", "cancel"]) {
  assert.match(label, DENY);
  assert.doesNotMatch(label, ALLOW);
}

console.log("ok");
