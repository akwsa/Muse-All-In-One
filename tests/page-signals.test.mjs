// Sinyal halaman tidak boleh saling menimpa.
// Halaman yang tidak sedang tampil menembakkan banyak timer sekaligus; dulu
// kartu izin yang dikirim lebih dulu hilang tertimpa kartu berikutnya.
// Jalankan: node tests/page-signals.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const script = read("src-tauri/core/src/outbox.rs").split('r#"')[1].split('"#')[0];

let now = 1000;
let tick;
const sent = [];
const page = {
  location: { assign: (url) => sent.push(url) },
  Date: { now: () => now },
  setInterval: (fn) => (tick = fn),
};
page.window = page;
vm.runInNewContext(script, page);
const seen = (url) => page.__museDeckSignalSeen(Number(url.match(/[?&]n=(\d+)$/)[1]));

// Tiga sinyal pada saat yang sama: satu per satu, urut.
page.__museDeckSignal("/card?d=a");
page.__museDeckSignal("/card?d=b");
page.__museDeckSignal("/idle");
assert.deepEqual(sent, ["/card?d=a&n=1"]);

// Belum dikonfirmasi: dikirim ulang, tidak dilompati.
tick();
assert.equal(sent.length, 1);
now += 1500;
tick();
assert.equal(sent.pop(), "/card?d=a&n=1");

seen(sent[0]);
assert.equal(sent.at(-1), "/card?d=b&n=2");
seen(sent[0]); // konfirmasi lama tidak membuang yang sedang menunggu
assert.equal(sent.at(-1), "/card?d=b&n=2");
seen(sent.at(-1));
assert.equal(sent.at(-1), "/idle?n=3");
seen(sent.at(-1));
now += 9000;
tick();
assert.equal(sent.length, 3);

// Semua skrip pengirim memakai antrean ini, dan antreannya dipasang lebih dulu.
const approve = read("src-tauri/core/src/autoapprove.rs").split("mod tests")[0];
assert.doesNotMatch(approve, /location\.assign/);
assert.equal(read("src-tauri/core/src/radar.rs").match(/location\.assign\(/g).length, 1);
assert.match(read("src-tauri/src/lib.rs"), /outbox::init_script\(\),\s*isolation::init_script/);

console.log("ok");
