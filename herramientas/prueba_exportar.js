// «Exportar CSV» de Suscripciones y los demás archivos que Brota guarda en tu equipo (diseno/exportar-suscripciones.md).
// El código de la página y el servidor de verdad con datos inventados; sin navegador ni internet.
const fs = require("fs"), path = require("path"), os = require("os"), {spawn} = require("child_process");
const raiz = path.join(__dirname, "..");
const html = fs.readFileSync(path.join(raiz, "index.html"), "utf8").replace(/\r/g, "");
const trozo = (desde, hasta) => { const i = html.indexOf(desde), j = html.indexOf(hasta, i); if (i < 0 || j < 0) throw Error("no encuentro " + desde); return html.slice(i, j); };
const codigo = trozo("function bajar(", "async function borrarRegistro(");
let mal = 0;
const ok = (c, q) => { console.log((c ? "ok: " : "FALLA: ") + q); if (!c) mal++; };
const uc = n => "UC" + String(n).padStart(22, "0");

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
  const f = new Function("S", "ANDROID", "document", "URL", "Blob", "$", "toast", "esc", "navigator", "setTimeout", "getProg", "getWT", "searches", codigo + "\nreturn {bajar, exportSubs, exportData, celda};");
  return Object.assign(o, f({subs, history: [{id: "a", title: "Té & café"}]}, ANDROID, document, {createObjectURL: b => b, revokeObjectURL: b => o.sueltos.push(b)}, Blob, () => o.hoja, (t, err) => o.avisos.push({t, err}), x => String(x), {clipboard: portapapeles && {writeText: t => portapapeles(t, o)}},
    (g, ms) => o.luego = {g, ms}, () => ({a: .5}), () => ({"2026-12-30": 60}), () => ["pan"]));
}
const servidor = casa => {
  const p = spawn(process.env.PYTHON || (process.platform === "win32" ? "python" : "python3"), ["-X", "utf8", "-c", "import server\nh=server.make_server(0)\nprint('PUERTO',h.server_address[1],flush=True)\nh.serve_forever()"], {cwd: raiz, env: {...process.env, BROTA_HOME: casa}, stdio: ["ignore", "pipe", "ignore"]});
  return new Promise((bien, falla) => { let t = ""; p.stdout.on("data", d => { const m = /PUERTO (\d+)/.exec(t += d); if (m) bien({p, url: "http://127.0.0.1:" + m[1]}); }); p.on("exit", c => falla(new Error("el servidor se cerró: " + c))); });
};

(async () => {
  // 1. El archivo
  const raros = ['Hola, mundo "x"', "=HYPERLINK(\"http://malo.example\")", "+34 cocina", "-menos-", "@arroba", "'comillas'", "Canal 日本 🎬", "Dos\nlíneas"];
  const subs = raros.map((name, i) => ({id: uc(i), name}));
  let P = pagina([...subs, {id: "@soloalias", name: "Sin id"}, {id: "UCcorto", name: "Id raro"}, {id: uc(99)}]);
  P.exportSubs();
  const csv = await P.bajados[0].blob.text(), lineas = csv.split("\n");
  ok(P.bajados.length === 1 && P.bajados[0].nombre === "subscriptions.csv" && P.bajados[0].blob.type === "text/csv", "se guarda como subscriptions.csv");
  ok(lineas[0] === "ID del canal,URL del canal,Título del canal" && lineas[1] === `${uc(0)},http://www.youtube.com/channel/${uc(0)},"Hola, mundo ""x"""`, "mismo formato que Google Takeout");
  ok(!/,"[=+\-@]/.test(csv) && csv.includes(`"'=HYPERLINK(`), "ningún nombre se ejecuta como fórmula en una hoja de cálculo");
  ok(!csv.includes("soloalias") && !csv.includes("UCcorto") && P.avisos.some(a => a.err && a.t.startsWith("2 canales se quedan fuera")), "los que no tienen identificador se quedan fuera, y se dice cuántos");
  ok(csv.includes(`"${uc(99)}"`), "un canal sin nombre sale con su identificador");
  ok(P.sueltos.length === 0 && P.luego.ms >= 1e4 && (P.luego.g(), P.sueltos.length === 1), "el archivo se suelta después, no mientras se descarga");
  P = pagina([{id: "@a", name: "A"}, {id: uc(1), name: "B"}]); P.exportSubs();
  ok(P.avisos[0].t.startsWith("Un canal se queda fuera"), "uno fuera: en singular");
  P = pagina(subs); P.exportSubs();
  ok(!P.avisos.length, "si están todos, ningún aviso");

  // 2. Ida y vuelta con el servidor de verdad
  const casa = fs.mkdtempSync(path.join(os.tmpdir(), "brota-exportar-")), {p, url} = await servidor(casa);
  try {
    const r = await (await fetch(url + "/api/importar-subs", {method: "POST", headers: {"Content-Type": "application/json"}, body: JSON.stringify({csv})})).json();
    ok(r.ok && r.importados === subs.length + 1, "Brota vuelve a importar el archivo entero");
    const van = Object.fromEntries(r.subs.map(c => [c.id, c.name]));
    ok(subs.every(c => van[c.id] === c.name.replace("\n", " ")), "y cada canal con su nombre de verdad, sin apóstrofos de más");
  } finally { p.kill(); await new Promise(r => setTimeout(r, 200)); fs.rmSync(casa, {recursive: true, force: true, maxRetries: 5}); }

  // 3. Tus datos
  P = pagina(subs); P.exportData();
  const d = JSON.parse(await P.bajados[0].blob.text());
  ok(P.bajados[0].nombre === "brota-mis-datos.json" && d.history[0].title === "Té & café" && d.progreso.a === .5 && d.tiempo_visto["2026-12-30"] === 60 && d.busquedas[0] === "pan" && d.exportado, "«Descargar todos mis datos» lleva todo lo de siempre");

  // 4. Android: su visor no descarga, así que se enseña el texto para copiarlo
  P = pagina(subs, true, async (t, o) => { o.copiado = t; }); P.exportData();
  ok(!P.bajados.length && P.hoja.abierta && P.html.includes("brota-mis-datos.json") && JSON.parse(P.hoja.texto.value).history.length === 1, "en Android sale el texto con su nombre, sin intentar descargar");
  P.hoja.botones[0].onclick(); await new Promise(r => setTimeout(r));
  ok(P.copiado === P.hoja.texto.value && P.avisos.at(-1).t === "Copiado", "«Copiar» lo copia entero");
  P.hoja.botones[1].onclick();
  ok(P.hoja === null, "«Cerrar» lo quita");
  P = pagina(subs, true, async () => { throw Error("sin permiso"); }); P.orden = true; P.exportSubs(); P.hoja.botones[0].onclick(); await new Promise(r => setTimeout(r));
  ok(P.hoja.texto.elegido && subs.every(c => P.copiado.includes(c.id)) && P.avisos.at(-1).t === "Copiado", "sin permiso para el portapapeles, se copia de la otra forma");
  P = pagina(subs, true); P.exportSubs(); P.hoja.botones[0].onclick(); await new Promise(r => setTimeout(r));
  ok(P.avisos.at(-1).err && /Mantén pulsado/.test(P.avisos.at(-1).t), "si no se puede de ninguna forma, dice cómo hacerlo a mano");
  process.exit(mal ? 1 : 0);
})();
