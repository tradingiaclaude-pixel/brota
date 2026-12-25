// Reproductor (index.html): si cambias de vídeo mientras se buscan otra vez los relacionados, los del anterior no se pintan.
// Uso: node herramientas/prueba_relacionados.js
const fs = require("fs"), path = require("path"), assert = require("assert");
const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8").replace(/\r/g, "");
const a = html.indexOf("const rel = await related(v0);"), fin = 'loading("Sin relacionados.");', b = html.indexOf(fin, a);
assert(a >= 0 && b > a, "no encuentro los relacionados");
const AsyncFunction = (async () => {}).constructor;
const corre = new AsyncFunction("$", "related", "dP", "v0", "id", "VIDS", "window", "S", "trial", "feedSig", "prefetch", "toast", "thumb", "esc", "chanLink", "fmt", "loading", "go", "ic", "ext",
  "let WATCHING = id, QUEUE = null; const irse = f => { WATCHING = f; };\n" +
  "const pide = related; related = v => pide(v, irse);\n" + html.slice(a, b + fin.length));

// vuelta: al segundo intento de buscar relacionados, el usuario ya está en otra parte
const caso = async (queda, otro) => {
  const rel = {innerHTML: "antes"}, window = {NEXT: "siguiente-bueno"};
  let vez = 0, fuera = false;
  const $ = i => fuera && !queda ? null : i === "rel" ? rel : {};
  await corre($, async (v, irse) => { if (++vez === 1) return []; fuera = true; irse(otro); return [{id: "viejo", title: "Viejo"}]; },
    Promise.resolve(), {id: "uno"}, "uno", {}, window, {genes: {}}, () => null, () => null, () => {}, () => {}, () => "", x => x, () => "", x => x, x => x, () => {}, () => "", () => false);
  return {rel, window};
};

(async () => {
  await caso(false, "");  // sales del reproductor: antes lanzaba un error
  console.log("BIEN salir del reproductor no da error");
  const {rel, window} = await caso(true, "dos");  // pasas a otro vídeo
  assert.strictEqual(rel.innerHTML, "antes", "pinta en «dos» los relacionados de «uno»");
  assert.strictEqual(window.NEXT, "siguiente-bueno", "cambia el siguiente vídeo de «dos»");
  console.log("BIEN el otro vídeo conserva sus relacionados y su siguiente");
})().catch(e => { console.log("FALLO", e.message); process.exit(1); });
