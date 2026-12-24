// Membuat THIRD-PARTY-LICENSES.html dari paket yang benar-benar ikut dirilis.
// Jalankan setiap kali dependensi berubah: npm run licenses
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync, existsSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const targets = [
  "x86_64-unknown-linux-gnu",
  "x86_64-pc-windows-msvc",
  "aarch64-linux-android",
  "armv7-linux-androideabi",
];

const isLicense = (f) => /^(licen[cs]e|copying|copyright|notice|unlicense|ofl)/i.test(f);

function texts(dir) {
  const files = readdirSync(dir, { withFileTypes: true });
  const own = files.filter((f) => f.isFile() && isLicense(f.name)).map((f) => join(dir, f.name));
  const nested = files
    .filter((f) => f.isDirectory() && /^licen[cs]es?$/i.test(f.name))
    .flatMap((d) => readdirSync(join(dir, d.name)).map((f) => join(dir, d.name, f)));
  return [...own, ...nested].sort().map((f) => readFileSync(f, "utf8").trim()).filter(Boolean);
}

function rust() {
  const cargo = (...args) => execFileSync("cargo", args, { encoding: "utf8", maxBuffer: 1 << 28 });
  const shipped = new Set();
  for (const t of targets) {
    const tree = cargo("tree", "--locked", "-p", "sonara", "-e", "normal", "--target", t, "--prefix", "none", "-f", "{p}");
    for (const line of tree.split("\n")) {
      const m = /^(\S+) v(\S+)/.exec(line);
      if (m) shipped.add(`${m[1]}@${m[2]}`);
    }
  }
  return JSON.parse(cargo("metadata", "--locked", "--format-version", "1"))
    .packages.filter((p) => p.source && shipped.has(`${p.name}@${p.version}`))
    .map((p) => ({
      name: p.name,
      version: p.version,
      license: p.license ?? "lihat teks",
      url: p.repository ?? `https://crates.io/crates/${p.name}`,
      texts: texts(join(p.manifest_path, "..")),
    }));
}

function npm() {
  const seen = new Map();
  const visit = (name) => {
    if (seen.has(name)) return;
    const dir = join("node_modules", name);
    if (!existsSync(dir)) return;
    const p = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
    const repo = typeof p.repository === "string" ? p.repository : p.repository?.url;
    seen.set(name, {
      name,
      version: p.version,
      license: p.license,
      url: p.homepage ?? repo ?? `https://www.npmjs.com/package/${name}`,
      texts: texts(dir),
    });
    Object.keys(p.dependencies ?? {}).forEach(visit);
  };
  // Svelte tercatat sebagai alat build, tetapi runtime-nya ikut di dalam bundel.
  Object.keys(JSON.parse(readFileSync("package.json", "utf8")).dependencies).forEach(visit);
  visit("svelte");
  return [...seen.values()];
}

// Paket Maven yang masuk APK, semuanya Apache-2.0. Jackson membawa FastDoubleParser
// (MIT) dan bigint (BSD-2-Clause); teks keduanya ada di META-INF dalam APK.
const android = [
  ["AndroidX (activity, appcompat, core, lifecycle, webkit)", "https://developer.android.com/jetpack/androidx"],
  ["Material Components for Android", "https://github.com/material-components/material-components-android"],
  ["Kotlin Standard Library dan kotlinx.coroutines", "https://github.com/JetBrains/kotlin"],
  ["Jackson (databind, core, annotations, datatype-json-org; memuat FastDoubleParser, MIT, dan bigint, BSD-2-Clause)", "https://github.com/FasterXML/jackson"],
  ["Tauri Android", "https://github.com/tauri-apps/tauri"],
];

const esc = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const href = (u) => esc(u.replace(/^git\+/, "").replace(/^git:/, "https:").replace(/\.git$/, ""));

// Pustaka biner yang dibawa webview2-com-sys tanpa menyertakan lisensinya.
const extra = [
  {
    name: "WebView2Loader (khusus Windows)",
    version: "bawaan webview2-com-sys",
    license: "BSD-3-Clause",
    url: "https://www.nuget.org/packages/Microsoft.Web.WebView2",
    texts: [readFileSync("licenses/WebView2Loader.txt", "utf8").trim()],
  },
];

const packages = [...rust(), ...npm(), ...extra].sort((a, b) => a.name.localeCompare(b.name));
const bodies = new Map();
for (const p of packages) {
  p.refs = p.texts.map((t) => {
    const key = t.replace(/\s+/g, " ");
    if (!bodies.has(key)) bodies.set(key, { id: bodies.size + 1, text: t, users: [] });
    const body = bodies.get(key);
    body.users.push(p.name);
    return body.id;
  });
}

const rows = packages
  .map((p) => {
    const refs = p.refs.map((r) => `<a href="#t${r}">teks ${r}</a>`).join(", ") || "tidak disertakan paketnya";
    return `<tr><td><a href="${href(p.url)}">${esc(p.name)}</a></td><td>${esc(p.version)}</td><td>${esc(p.license)}</td><td>${refs}</td></tr>`;
  })
  .join("\n");
const sections = [...bodies.values()]
  .map((b) => `<section id="t${b.id}"><h3>Teks ${b.id}</h3><p>${esc([...new Set(b.users)].join(", "))}</p><pre>${esc(b.text)}</pre></section>`)
  .join("\n");

writeFileSync(
  "THIRD-PARTY-LICENSES.html",
  `<!doctype html>
<html lang="id">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width">
<title>Lisensi pihak ketiga Sonara</title>
<style>
body { font: 15px/1.6 system-ui, sans-serif; max-width: 980px; margin: 2rem auto; padding: 0 1rem; color-scheme: light dark; }
table { border-collapse: collapse; width: 100%; } td, th { text-align: left; padding: .3rem .6rem .3rem 0; border-bottom: 1px solid #8884; }
pre { white-space: pre-wrap; font-size: 12.5px; background: #8881; padding: 1rem; border-radius: 8px; }
</style>
<h1>Lisensi pihak ketiga</h1>
<p>Sonara berlisensi GPL-3.0-only. Paket di bawah ini ikut di dalam aplikasinya dan tetap memakai lisensi masing-masing.
Berkas ini dibuat otomatis oleh <code>scripts/licenses.mjs</code>.</p>
<p>Kode sumber paket MPL-2.0 (di antaranya symphonia) tidak diubah dan tersedia lewat tautan di tabel.</p>
<h2>Paket Android (Apache-2.0)</h2>
<ul>${android.map(([n, u]) => `<li><a href="${u}">${n}</a></li>`).join("")}</ul>
<h2>Paket Rust dan antarmuka</h2>
<table><tr><th>Paket</th><th>Versi</th><th>Lisensi</th><th>Teks</th></tr>
${rows}
</table>
<h2>Teks lisensi</h2>
${sections}
</html>
`,
);

const missing = packages.filter((p) => !p.texts.length);
console.log(`${packages.length} paket, ${bodies.size} teks lisensi, ${missing.length} paket tanpa berkas lisensi`);
if (missing.length) console.log(missing.map((p) => `  ${p.name} ${p.version}: ${p.license}`).join("\n"));
