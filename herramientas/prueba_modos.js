// Modos del algoritmo (diseno/modos-algoritmo.md): guardar, usar, deshacer, exportar e importar, y que una versión anterior no los pierda.
// El código de la página y el servidor de verdad con datos inventados; sin navegador ni internet.
const fs = require("fs"), path = require("path"), os = require("os"), {spawn} = require("child_process");
const raiz = path.join(__dirname, "..");
const html = fs.readFileSync(path.join(raiz, "index.html"), "utf8").replace(/\r/g, "");
const trozo = (desde, hasta) => { const i = html.indexOf(desde), j = html.indexOf(hasta, i); if (i < 0 || j < 0) throw Error("no encuentro " + desde); return html.slice(i, j); };
const codigo = trozo("const GENES0 = ", "\n") + "\n" + trozo("const genes = ", "\n") + "\n" + trozo("const KNOBS = ", "\n") + "\n" + trozo("const norm = ", "\n") + "\n" + trozo("const limpiaNombre = ", "\n") + "\n"
  + trozo("const algoHist = ", "const propuesta = ") + trozo("// --- Modos del algoritmo", "// --- «Tengo un rato»");
let mal = 0;
const ok = (c, q) => { console.log((c ? "ok: " : "FALLA: ") + q); if (!c) mal++; };

function pagina(S = {}, o = {}) {
  const e = {avisos: [], bajado: null, guardados: 0, nombre: "", quitado: 0, prueba: null, n: 0, ...o};
  S = {interests: "pan, timple", knobs: {explore: .3, fresh: .4}, reglas: [], genes: {}, modos: [], modo: null, modoAntes: null, ...S};
  const mundo = {S, trial: () => e.prueba, save: () => e.guardados++, route: () => {}, toast: t => e.avisos.push(t), newId: () => "id" + ++e.n, askText: async () => e.nombre,
    bajar: (n, t, x) => e.bajado = {n, t, x}, localStorage: {removeItem: () => e.quitado++}, esc: x => String(x).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;"), ic: () => "", fxOn: () => !!o.infantil, ANDROID: false};
  const f = new Function(...Object.keys(mundo), codigo + "\nreturn {modoGuarda, modoUsa, modoDeshace, modoActualiza, modoBorra, modoExporta, modoImporta, modoLee, modosPanel, modosFila, genes};");
  return Object.assign(e, f(...Object.values(mundo)), {S});
}
const servidor = (casa, dir = raiz) => {
  const p = spawn(process.env.PYTHON || (process.platform === "win32" ? "python" : "python3"), ["-X", "utf8", "-c", "import server\nh=server.make_server(0)\nprint('PUERTO',h.server_address[1],flush=True)\nh.serve_forever()"], {cwd: dir, env: {...process.env, BROTA_HOME: casa}});
  return new Promise((bien, falla) => { let t = ""; p.stdout.on("data", d => { const m = /PUERTO (\d+)/.exec(t += d); if (m) bien({p, url: "http://127.0.0.1:" + m[1]}); }); p.on("exit", c => falla(new Error("el servidor se cerró: " + c))); });
};

(async () => {
  // 1. Guardar, usar y deshacer
  const P = pagina(), S = P.S, W2 = [1, 1, 1, 1, 1, 1, 1, 1];
  P.nombre = "Aprender"; await P.modoGuarda();
  ok(S.modos.length === 1 && S.modo === "id1" && S.modos[0].temas === "pan, timple", "se guarda con su nombre y queda puesto");
  Object.assign(S, {interests: "jazz", knobs: {explore: .9, fresh: .1}, reglas: [{src: "Hoy, más jazz", t: 5}], genes: {w: W2, vigila: {t: 1}}});
  ok(/Puesto, con cambios/.test(P.modosPanel()), "si algo cambia después, lo dice");
  P.nombre = "  RELAX \n"; await P.modoGuarda();
  ok(S.modos[1].name === "RELAX" && /1 regla/.test(P.modosPanel()), "el nombre se limpia");
  P.nombre = "relax"; await P.modoGuarda(); ok(S.modos.length === 2 && P.avisos.at(-1) === "Ya tienes un modo con ese nombre.", "no hay dos con el mismo nombre");
  P.modoUsa("id1");
  ok(S.interests === "pan, timple" && S.knobs.explore === .3 && S.reglas.length === 0 && P.genes()[0] === 1.5 && S.modo === "id1", "usar un modo cambia pesos, mandos, intereses y reglas");
  ok(S.genes.hist.at(-1).de === "Modo «Aprender»" && !S.genes.vigila && P.quitado > 0, "queda en las versiones del algoritmo, no se vigila como una mejora automática y el Inicio se rehace");
  P.modoDeshace();
  ok(S.interests === "jazz" && S.knobs.explore === .9 && S.reglas[0].t === 5 && P.genes()[0] === 1 && S.modo === "id2" && S.modoAntes === null, "deshacer deja todo como estaba, hasta la fecha de las reglas");
  P.modoUsa("id2"); ok(S.reglas[0].t > 5 && S.modos[1].reglas[0].t === 5, "una regla de «Hoy» vale desde que pones el modo");
  S.interests = "jazz, dibujo"; P.modoActualiza("id2"); ok(S.modos[1].temas === "jazz, dibujo" && !/con cambios/.test(P.modosPanel()), "«Guardar cambios» actualiza la foto");
  P.prueba = {de: "Ana"}; const antes = JSON.stringify(S); P.modoUsa("id1"); P.modoDeshace(); P.modoActualiza("id2"); await P.modoGuarda();
  ok(JSON.stringify(S) === antes && P.modosFila() === "", "mientras pruebas el algoritmo de otra persona no se toca nada"); P.prueba = null;
  const b = {dataset: {}, classList: {add() {}}, setAttribute() {}}; P.modoBorra("id2", b); ok(S.modos.length === 2, "borrar pide una segunda pulsación");
  P.modoBorra("id2", b); ok(S.modos.length === 1 && S.modo === null && S.interests === "jazz, dibujo", "al borrar un modo, tu algoritmo se queda como está");
  ok(pagina({modos: S.modos}, {infantil: true}).modosFila() === "", "en concentración y perfil infantil no sale en Inicio");

  // 2. Ida y vuelta del archivo
  const foto = {id: "x", name: "Música & más", w: [1.5, .6, .5, .3, .5, 1.2, 1, .8], knobs: {explore: .5, fresh: .5}, temas: "música, 日本", reglas: [{src: "Menos cocina", t: 1}]};
  const E = pagina({modos: [foto], history: [{title: "secreto"}]}); E.modoExporta("x");
  ok(E.bajado.n === "brota-modo-musica-mas.json" && !E.bajado.x.includes("secreto"), "el archivo lleva el modo y nada del historial");
  const I = pagina(); await I.modoImporta(null, E.bajado.x);
  const sinId = ({id, reglas, ...m}) => JSON.stringify({...m, reglas: reglas.map(r => r.src)}, ["name", "w", "knobs", "explore", "fresh", "temas", "reglas"]);
  ok(sinId(I.S.modos[0]) === sinId(foto), "al importarlo es el mismo modo");
  ok(I.S.modo === null && I.S.interests === "pan, timple", "importar no lo pone");
  await I.modoImporta(null, E.bajado.x); ok(I.S.modos[1].name === "Música & más 2", "si el nombre está cogido, le pone un número");
  for (let i = 0; i < 15; i++) await I.modoImporta(null, E.bajado.x);
  ok(I.S.modos.length === 12 && I.avisos.at(-1) === "Puedes tener como mucho 12 modos.", "doce como mucho");

  // 3. Archivos malos
  const base = JSON.parse(E.bajado.x), lee = x => P.modoLee(typeof x === "string" ? x : JSON.stringify(x));
  const malos = ["", "{", "null", "[]", "3", {...base, brota: "otra"}, {...base, v: 2}, {...base, name: 3}, {...base, w: [1, 2]}, {...base, w: [1, 2, 3, 4, 5, 6, 7, "8"]}, {...base, w: Array(8).fill(null)}, {...base, temas: "x".repeat(60e3)}];
  ok(malos.every(x => lee(x) === null), "lo que no es un modo no entra");
  const r = lee({...base, name: "<img onerror=x>\u202e\u0000" + "n".repeat(99), w: [99, -5, 1, 1, 1, 1, 1, 1], knobs: {explore: 7, fresh: "a", __proto__x: 1}, temas: 9, reglas: [1, null, "Menos a;Nada de b\nMás c", "z".repeat(500)], history: [1], hidden: 1});
  ok(r.name.length === 40 && !/[\u202e\u0000]/.test(r.name) && r.w[0] === 3 && r.w[1] === 0 && r.knobs.explore === 1 && r.knobs.fresh === .4 && r.temas === "" && !/[;\n]/.test(r.reglas[0].src) && r.reglas.length === 2 && r.reglas[1].src.length === 120, "los valores se ajustan a sus límites");
  ok(Object.keys(r).join() === "name,w,knobs,temas,reglas", "nada desconocido se cuela");
  const X = pagina(); await X.modoImporta(null, JSON.stringify({...base, name: "<img src=x onerror=alert(1)>"}));
  ok(!/<img/.test(X.modosPanel() + X.modosFila()), "un nombre con código se enseña como texto");

  // 4. En el servidor
  const casa = fs.mkdtempSync(path.join(os.tmpdir(), "brota-modos-")), arch = path.join(casa, "datos.json"), disco = () => JSON.parse(fs.readFileSync(arch, "utf8"));
  fs.writeFileSync(arch, JSON.stringify({history: [], interests: "pan", rev: 4, otra: 1}));
  const {p, url} = await servidor(casa), pon = s => fetch(url + "/api/state", {method: "POST", headers: {"Content-Type": "application/json"}, body: JSON.stringify(s)}).then(r => r.json());
  try {
    const viejo = {history: [], liked: [], interests: "pan"}; // lo que manda la página de la 3.8.4, que no sabe de modos
    await pon({...viejo, modos: [foto, {id: "", name: "mal", w: foto.w}, "basura", {id: "y", name: "corto", w: [1]}], modo: "x", modoAntes: {...foto, modo: null}, rev: 4});
    let d = disco();
    ok(d.modos.length === 1 && d.modos[0].name === "Música & más" && d.modo === "x" && d.modoAntes.temas === "música, 日本" && d.otra === 1, "el servidor los guarda y descarta los que no tienen su forma");
    ok(JSON.stringify(d.modos[0].w) === JSON.stringify(foto.w) && d.modos[0].reglas[0].src === "Menos cocina", "sin cambiar ni un valor");
    await pon({...viejo, interests: "otro", rev: d.rev}); d = disco();
    ok(d.interests === "otro" && d.modos.length === 1 && d.modo === "x" && d.modoAntes, "una página que no los conoce no los borra");
    await pon({...viejo, modos: [], modo: null, modoAntes: null, rev: d.rev}); d = disco();
    ok(d.modos.length === 0 && d.modo === null && d.modoAntes === null, "y borrarlos los borra");
  } finally { p.removeAllListeners("exit"); p.kill(); await new Promise(r => p.once("close", r)); fs.rmSync(casa, {recursive: true, force: true}); }
  console.log(mal ? `${mal} fallos` : "Todo bien"); process.exit(mal ? 1 : 0);
})();
