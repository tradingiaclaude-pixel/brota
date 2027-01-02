// «Descargar todos mis datos» y los demás archivos que Brota guarda en tu equipo, también en Android.
// El código de la página con datos inventados; sin navegador ni internet.
const fs = require("fs"), path = require("path");
const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8").replace(/\r/g, "");
const trozo = (desde, hasta) => { const i = html.indexOf(desde), j = html.indexOf(hasta, i); if (i < 0 || j < 0) throw Error("no encuentro " + desde); return html.slice(i, j); };
const codigo = trozo("function bajar(", "async function borrarRegistro(");
let mal = 0;
const ok = (c, q) => { console.log((c ? "ok: " : "FALLA: ") + q); if (!c) mal++; };
const subs = [{id: "UC" + "0".repeat(22), name: "Canal 日本 🎬"}];

function pagina(subs, ANDROID = false, portapapeles) {
  const o = {bajados: [], avisos: [], sueltos: [], html: "", copiado: null, hoja: null};
  const document = {
    createElement: () => ({click() { o.bajados.push({nombre: this.download, blob: this.href}); }}),
    body: {insertAdjacentHTML: (_, h) => {
      o.html = h;
      const texto = {value: "", select() { this.elegido = true; }}, botones = [{}, {}];
      o.hoja = {texto, botones, abierta: false, showModal() { this.abierta = true; }, close() { this.abierta = false; this.onclose(); }, remove() { o.hoja = null; }, querySelector: () => texto, querySelectorAll: () => botones};
    }},
    execCommand: () => o.orden === true && (o.copiado = o.hoja.texto.value, true),
  };
  const f = new Function("S", "ANDROID", "document", "URL", "Blob", "$", "toast", "esc", "navigator", "setTimeout", "getProg", "getWT", "searches", codigo + "\nreturn {bajar, exportData, celda};");
  return Object.assign(o, f({subs, history: [{id: "a", title: "Té & café"}]}, ANDROID, document, {createObjectURL: b => b, revokeObjectURL: b => o.sueltos.push(b)}, Blob, () => o.hoja, (t, err) => o.avisos.push({t, err}), x => String(x), {clipboard: portapapeles && {writeText: t => portapapeles(t, o)}},
    (g, ms) => o.luego = {g, ms}, () => ({a: .5}), () => ({"2026-12-30": 60}), () => ["pan"]));
}

(async () => {
  // 1. Tus datos
  P = pagina(subs); P.exportData();
  const d = JSON.parse(await P.bajados[0].blob.text());
  ok(P.bajados[0].nombre === "brota-mis-datos.json" && d.history[0].title === "Té & café" && d.progreso.a === .5 && d.tiempo_visto["2026-12-30"] === 60 && d.busquedas[0] === "pan" && d.exportado, "«Descargar todos mis datos» lleva todo lo de siempre");
  ok(P.sueltos.length === 0 && P.luego.ms >= 1e4 && (P.luego.g(), P.sueltos.length === 1), "el archivo se suelta después, no mientras se descarga");
  ok(P.celda('=HYPERLINK("x")') === `"'=HYPERLINK(""x"")"` && P.celda("a, b") === '"a, b"', "en la lista de espera, ningún nombre se ejecuta como fórmula");

  // 2. Android: su visor no descarga, así que se enseña el texto para copiarlo
  P = pagina(subs, true, async (t, o) => { o.copiado = t; }); P.exportData();
  ok(!P.bajados.length && P.hoja.abierta && P.html.includes("brota-mis-datos.json") && JSON.parse(P.hoja.texto.value).history.length === 1, "en Android sale el texto con su nombre, sin intentar descargar");
  P.hoja.botones[0].onclick(); await new Promise(r => setTimeout(r));
  ok(P.copiado === P.hoja.texto.value && P.avisos.at(-1).t === "Copiado", "«Copiar» lo copia entero");
  P.hoja.botones[1].onclick();
  ok(P.hoja === null, "«Cerrar» lo quita");
  P = pagina(subs, true, async () => { throw Error("sin permiso"); }); P.orden = true; P.exportData(); P.hoja.botones[0].onclick(); await new Promise(r => setTimeout(r));
  ok(P.hoja.texto.elegido && P.copiado.includes(subs[0].id) && P.avisos.at(-1).t === "Copiado", "sin permiso para el portapapeles, se copia de la otra forma");
  P = pagina(subs, true); P.exportData(); P.hoja.botones[0].onclick(); await new Promise(r => setTimeout(r));
  ok(P.avisos.at(-1).err && /Mantén pulsado/.test(P.avisos.at(-1).t), "si no se puede de ninguna forma, dice cómo hacerlo a mano");
  process.exit(mal ? 1 : 0);
})();
