// Si otra ventana, la terminal o un agente guardan a la vez, se une lo de todos y no se pierde nada (diseno/datos-a-salvo.md).
// El código de la página contra un servidor de verdad, con datos inventados; sin navegador ni internet.
const fs = require("fs"), path = require("path"), os = require("os"), {spawn, spawnSync} = require("child_process");
const raiz = path.join(__dirname, "..");
const html = fs.readFileSync(path.join(raiz, "index.html"), "utf8").replace(/\r/g, "");
const trozo = (desde, hasta) => { const i = html.indexOf(desde), j = html.indexOf("\n", html.indexOf(hasta, i)); if (i < 0 || j < i) throw Error("no encuentro " + desde); return html.slice(i, j); };
const guardar = trozo("const local = () =>", "}).catch(avisoGuardar)"), arranque = html.split("\n").find(l => l.startsWith("loadConfig().then("));
const PY = process.env.PYTHON || (process.platform === "win32" ? "python" : "python3");
let mal = 0;
const ok = (c, q) => { console.log((c ? "ok: " : "FALLA: ") + q); if (!c) mal++; };
const igual = (a, b) => JSON.stringify(a) === JSON.stringify(b);

// --- 1. La unión, sola ---
const unir = new Function(guardar.slice(guardar.indexOf("function unir("), guardar.indexOf("const avisoGuardar")) + "return unir;")();
const v = (id, k = {}) => ({id, ...k}), ids = l => l.map(x => x.id).join("");
let base = {later: [v("a"), v("b"), v("c")], interests: "pan", knobs: {explore: .3, fresh: .4}, blocked: ["X"], lists: [{id: "L", name: "Uno", items: [v("a")]}]};
ok(igual(unir(base, base, base), base), "sin cambios, todo igual");
let r = unir(base, {...base, later: [v("a"), v("b"), v("c"), v("mio")]}, {...base, later: [v("a"), v("b"), v("c"), v("suyo")]});
ok(ids(r.later) === "abcsuyomio", "los dos añadimos a la misma lista: están las dos cosas");
r = unir(base, {...base, later: [v("b"), v("c")]}, {...base, later: [v("a"), v("b")]});
ok(ids(r.later) === "b", "cada uno quitó una cosa: se quitan las dos y no vuelven");
r = unir(base, {...base, later: [v("a"), v("b"), v("c"), v("z")]}, {...base, later: [v("a"), v("b"), v("c"), v("z", {de: "otro"})]});
ok(ids(r.later) === "abcz", "los dos guardamos el mismo vídeo: sale una vez");
r = unir({h: [v("a", {t: 1, vis: 0})]}, {h: [v("a", {t: 1, vis: .9})]}, {h: [v("a", {t: 5, vis: 0})]});
ok(igual(r.h, [v("a", {t: 5, vis: .9})]), "dentro de un mismo vídeo, cada dato de quien lo cambió");
r = unir(base, {...base, interests: "mío", knobs: {explore: .9, fresh: .4}}, {...base, interests: "suyo", knobs: {explore: .3, fresh: .1}});
ok(r.interests === "mío" && igual(r.knobs, {explore: .9, fresh: .1}), "en un valor suelto que cambiamos los dos vale lo tuyo; en los pesos, cada uno el suyo");
r = unir(base, {...base, blocked: ["X", "Y"]}, {...base, blocked: []});
ok(igual(r.blocked, ["Y"]), "también en las listas de nombres");
r = unir(base, {...base, lists: [{id: "L", name: "Otro nombre", items: [v("a"), v("m")]}]}, {...base, lists: [{id: "L", name: "Uno", items: [v("a"), v("s")]}, {id: "N", name: "Nueva", items: []}]});
ok(ids(r.lists) === "LN" && r.lists[0].name === "Otro nombre" && ids(r.lists[0].items) === "asm", "listas: el nombre nuevo, los vídeos de los dos y la lista que creó el otro");
r = unir(base, {...base, lists: []}, {...base, lists: [{id: "L", name: "Uno", items: [v("a"), v("s")]}]});
ok(!r.lists.length, "una lista que borraste no vuelve");
r = unir({canalTema: {A: {tema: "1"}, B: {tema: "1"}}}, {canalTema: {B: {tema: "1"}}}, {canalTema: {A: {tema: "1"}, B: {tema: "2"}}});
ok(igual(r.canalTema, {B: {tema: "2"}}), "quitar de un objeto también se respeta");
r = unir({}, {nuevo: 1, prueba: null}, {deOtraVersion: {x: 1}, prueba: {de: "x"}});
ok(r.nuevo === 1 && igual(r.deOtraVersion, {x: 1}), "lo que solo conoce uno de los dos se queda");
r = unir({reglas: [{src: "Más pan", t: 1}]}, {reglas: [{src: "Más pan", t: 1}, {src: "Menos ruido", t: 2}]}, {reglas: [{src: "Más pan", t: 1}, {src: "Más sol", t: 3}]});
ok(r.reglas.map(x => x.src).join() === "Más pan,Más sol,Menos ruido", "las reglas del algoritmo, por su texto");
ok(igual(unir({l: [[1], [2]]}, {l: [[1]]}, {l: [[1], [2], [3]]}).l, [[1]]), "una lista sin nada por lo que unirla: la tuya entera, sin romperse");

// --- 2. Dos páginas y la terminal contra el servidor de verdad ---
const espera = ms => new Promise(r => setTimeout(r, ms));
function servidor(casa) {
  const p = spawn(PY, ["-X", "utf8", "-c", "import server\nh=server.make_server(0)\nprint('PUERTO',h.server_address[1],flush=True)\nh.serve_forever()"], {cwd: raiz, env: {...process.env, BROTA_HOME: casa}, stdio: ["ignore", "pipe", "ignore"]});
  return new Promise((bien, falla) => { let t = ""; p.stdout.on("data", d => { const m = /PUERTO (\d+)/.exec(t += d); if (m) bien({p, url: "http://127.0.0.1:" + m[1]}); }); p.on("exit", c => falla(new Error("el servidor se cerró: " + c))); });
}
function pagina(url) {
  const avisos = [];
  const api = new Function("fetch", "toast", "localStorage", `
    let S = {subs: [], history: [], liked: [], later: [], lists: [], interests: "", rev: 0, genes: {}, shown: []}, CFG = {};
    const nada = () => {}, algGuardar = nada, algCargar = nada, route = nada, setNoShorts = nada, novedades = nada, exploreList = nada, checkNew = nada, loadConfig = async () => {};
    const conId = () => true, cleanInterests = x => x, setTimeout = nada, setInterval = nada;
    ${guardar}
    return {abrir: () => ${arranque.replace(/;\s*$/, "")}, guardar: () => save(), get S() { return S; }};`)((u, o) => fetch(url + u, o), (t, err) => avisos.push({t, err}), {});
  return Object.assign(api, {avisos});
}
(async () => {
  const casa = fs.mkdtempSync(path.join(os.tmpdir(), "brota-unir-")), disco = () => JSON.parse(fs.readFileSync(path.join(casa, "datos.json"), "utf8"));
  fs.writeFileSync(path.join(casa, "datos.json"), JSON.stringify({rev: 9, claude: false, history: [v("visto000001", {t: 1000})], later: [v("antes000001"), v("antes000002")], lists: [{id: "L", name: "Lista", items: []}], subs: [], deOtraVersion: {x: 1}}));
  const {p, url} = await servidor(casa);
  try {
    const A = pagina(url), B = pagina(url);
    await A.abrir(); await B.abrir();
    A.S.later.push(v("deA00000001")); A.S.later = A.S.later.filter(x => x.id !== "antes000001"); A.S.history.push(v("vistoenA001", {t: 5000}));
    B.S.liked.push(v("gustaB00001")); B.S.lists[0].items.push(v("listaB00001")); B.S.history.push(v("vistoenB001", {t: 3000}));
    await Promise.all([A.guardar(), B.guardar()]); // a la vez
    let d = disco();
    ok(ids(d.later) === "antes000002deA00000001" && ids(d.liked) === "gustaB00001" && ids(d.lists[0].items) === "listaB00001", "dos ventanas a la vez: en el disco está lo de las dos");
    ok(ids(d.history) === "visto000001vistoenB001vistoenA001", "el historial queda en orden de hora");
    ok(igual(d.deOtraVersion, {x: 1}), "lo que esta versión no conoce sigue ahí");
    ok([...A.avisos, ...B.avisos].filter(a => /ya tienes aquí lo último/.test(a.t)).length === 1 && ![...A.avisos, ...B.avisos].some(a => a.err), "la que llegó tarde lo dice, y no es un error");
    const s = await (await fetch(url + "/api/state")).json();
    s.subs.push({id: "UC" + "a".repeat(22), name: "Suscrito por un agente"}); s.later.push(v("agente00001"));
    await fetch(url + "/api/state", {method: "POST", headers: {"Content-Type": "application/json"}, body: JSON.stringify(s)});
    A.S.interests = "pan, ciencia"; await A.guardar(); d = disco();
    ok(d.interests === "pan, ciencia" && d.subs.length === 1 && ids(d.later).endsWith("agente00001") && A.S.subs.length === 1, "un agente guarda con Brota abierta: lo suyo entra y lo tuyo no se pierde");
    for (let i = 0; i < 12; i++) { A.S.later.push(v("rafagaA" + i)); B.S.liked.push(v("rafagaB" + i)); A.guardar(); B.guardar(); }
    await A.guardar(); await B.guardar(); d = disco();
    ok(d.later.filter(x => x.id.startsWith("rafagaA")).length === 12 && d.liked.filter(x => x.id.startsWith("rafagaB")).length === 12, "24 guardados cruzados seguidos: no falta ninguno");
    await A.guardar(); await B.guardar(); await A.guardar();
    ok(igual(A.S.later, B.S.later) && A.S.rev >= B.S.rev && !A.avisos.concat(B.avisos).some(a => a.err), "al final las dos ventanas tienen lo mismo");
  } finally { p.kill(); await espera(200); }

  // la orden «brota» mientras la página está abierta
  const {p: p2, url: url2} = await servidor(casa);
  try {
    const A = pagina(url2); await A.abrir();
    const brota = (...orden) => spawnSync(PY, ["-X", "utf8", "terminal.py", ...orden], {cwd: raiz, env: {...process.env, BROTA_HOME: casa, BROTA_PORT: new URL(url2).port}, encoding: "utf8", timeout: 60000}).status;
    const bien = brota("ajustes", "intereses", "pan,", "sol") === 0 && brota("quitar", "ver-mas-tarde", "agente00001", "--si") === 0;
    A.S.liked.push(v("despues0001")); await A.guardar();
    const d = disco();
    ok(bien && d.interests === "pan, sol" && !d.later.some(x => x.id === "agente00001") && d.liked.some(x => x.id === "despues0001"), "la terminal cambia cosas con la página abierta: vale lo de las dos");
  } finally { p2.kill(); await espera(200); fs.rmSync(casa, {recursive: true, force: true, maxRetries: 5}); }
  process.exit(mal ? 1 : 0);
})();
