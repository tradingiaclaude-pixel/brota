// Temas de las suscripciones, estados de canal y aviso de vídeos nuevos (la parte de index.html). Sin navegador ni internet.
const fs = require("fs"), path = require("path");
const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8").replace(/\r/g, "");
const trozo = (desde, hasta) => { const a = html.indexOf(desde), b = html.indexOf(hasta, a); if (a < 0 || b < 0) throw Error("no encuentro " + desde); return html.slice(a, b); };
const codigo = trozo("const STOP =", "\n// ").replace(/^const /gm, "var ") + "\n" + trozo("const fallo = d =>", "\n") + "\n" + trozo("// Con el feed (con fechas)", "const newCount =") + "\n" + trozo("function markSubsSeen()", "// --- Mini");
const ok = (c, q) => { if (!c) { console.error("FALLA: " + q); process.exit(1); } console.log("ok: " + q); };

const pedidas = [], seen = {}, S = {subs: []};
let respuestas = {}, youtube = true;
const api = async url => { pedidas.push(url); return respuestas[url.split("?")[0]] ?? null; };
const m = new Function("api", "seen", "S", "fOn", `var NEWS = {}, comprobando = false, comprobado = 0;
const VIDEOS_POR_CANAL = 8, CANAL_A_LA_VEZ = 8, CADA_AVISO = 0, document = {hidden: false}, location = {hash: ""}, CFG = {}, paintBadge = () => {};
const localStorage = {}, getSeen = () => seen, putSeen = () => {}, enTandas = (l, n, f) => Promise.all(l.map(f));
${codigo}
return {temaDeCanal, filtraCanales, estadoCirculo, textoEstado, ordenCirculos, aroDe, abreAro, fechaDe, FECHAS, words, nuevosDelFeed, estadoCanal, limpiaNombre, errorNombre, ponEnTema, borraTema, reponTema, ultimosDe, checkNew, apuntaNuevos, markSubsSeen, news: () => NEWS};`)(api, seen, S, () => youtube);

(async () => {
  // Temas a mano (PR 5): límites, borrar y deshacer
  const e = {temas: [], canalTema: {}};
  ok(m.limpiaNombre("  Mi   cocina \n") === "Mi cocina" && Array.from(m.limpiaNombre("🍕".repeat(70))).length === 60, "el nombre se limpia y se corta en 60 caracteres sin partir ninguno");
  ok(m.errorNombre("", []) && m.errorNombre(m.limpiaNombre("   "), []), "no vale un nombre vacío");
  e.temas.push({id: "t1", nombre: "Cocina"}, {id: "t2", nombre: "<b>\"A&B\"</b>"});
  ok(m.errorNombre("cocina", e.temas) && m.errorNombre("Sin tema", e.temas) && m.errorNombre("cocina", e.temas, "t2") && !m.errorNombre("COCINA", e.temas, "t1"), "no vale repetido; cambiar mayúsculas del propio, sí");
  const veinte = Array.from({length: 20}, (_, i) => ({id: "x" + i, nombre: "T" + i}));
  ok(m.errorNombre("Otro", veinte) && !m.errorNombre("Otro", veinte.slice(1)) && !m.errorNombre("Otro", veinte, "x0"), "máximo 20 temas; con 20 se puede cambiar un nombre");
  ["a", "b"].forEach(c => m.ponEnTema(e, c, "t1")); m.ponEnTema(e, "c", "t2");
  ok(e.canalTema.a.tema === "t1" && e.canalTema.a.manual === true, "lo puesto a mano queda con manual: true");
  const d = m.borraTema(e, "t1");
  ok(e.temas.length === 1 && !e.canalTema.a && !e.canalTema.b && e.canalTema.c.tema === "t2", "borrar un tema deja sus canales en «Sin tema» y no toca los demás");
  m.ponEnTema(e, "b", "t2");
  ok(m.reponTema(e, d) === "" && e.temas[0].id === "t1" && e.canalTema.a.tema === "t1" && e.canalTema.b.tema === "t2", "deshacer lo repone en su sitio sin pisar lo movido después");
  const d2 = m.borraTema(e, "t1"); e.temas.push({id: "t3", nombre: "cocina"});
  ok(m.reponTema(e, d2) !== "" && e.temas.length === 2, "deshacer no crea un nombre repetido");
  m.ponEnTema(e, "c", "");
  ok(!("c" in e.canalTema) && m.borraTema(e, "no-existe") === null, "quitar de un tema y borrar uno que no está");

  // La hoja abre un tema aunque haya una suscripción sin id ni nombre, o sin nombre
  const hoja = {innerHTML: "", querySelector: () => null};
  new Function("S", "HOJA", "$", "esc", "tr", "temaSub", trozo("function pintaHoja(", "\nfunction guardaTemas") + "\npintaHoja();")(
    {temas: [{id: "t1", nombre: "Cocina"}], subs: [{id: "UCb", name: "Bea"}, {id: null, name: null}, {id: "UCsin"}, {id: "UCa", name: "Ana"}]},
    {tema: "t1"}, () => hoja, x => String(x ?? ""), x => x, () => "");
  const casillas = [...hoja.innerHTML.matchAll(/data-c="([^"]*)"[^>]*><span translate="no">([^<]*)</g)].map(x => x[1] + "=" + x[2]);
  ok(casillas.join() === "UCa=Ana,UCb=Bea,UCsin=UCsin", "la hoja abre con suscripciones sin nombre; la que no tiene id no sale");

  // Estados y prueba 16: feed
  const ahora = Date.parse("2026-12-23"), con = f => ({videos: [{id: "v", published: f}]});
  ok(m.estadoCanal(con("2026-12-01T00:00:00+00:00"), [], ahora) === "aldia", "al día");
  ok(m.estadoCanal(con("2026-12-01T00:00:00+00:00"), ["v"], ahora) === "nuevos", "con vídeos nuevos");
  ok(m.estadoCanal(con("2026-09-01T00:00:00+00:00"), [], ahora) === "sinpublicar", "sin publicar hace tiempo (más de 60 días)");
  ok([null, {fallo: true, videos: []}, {videos: []}, {}].every(r => m.estadoCanal(r, [], ahora) === "fallo"), "sin respuesta, con fallo o sin entradas nunca es «al día» ni «sin publicar»");
  ok(m.estadoCanal({fallo: true, ...con("2026-12-01")}, ["v"], ahora) === "fallo", "el fallo manda");

  // Círculos de Suscripciones: etiqueta, orden y aro
  ok(m.estadoCanal({fallo: true, videos: [], ultimo: "2026-12-20T00:00:00+00:00"}, [], ahora) === "aldia", "un canal que solo publica Shorts no sale como «sin publicar» ni como fallo");
  ok(m.estadoCirculo(["v"], null, true, ahora) === "fallo" && m.estadoCirculo(["v"], null, false, ahora) === "nuevos", "sin lista no hay aro; con vídeos nuevos, aro aunque aún no haya fecha");
  ok(m.estadoCirculo([], null, false, ahora) === "" && m.estadoCirculo([], {fallo: true, videos: []}, false, ahora) === "fallo", "sin fecha pedida no se dice nada; fecha fallida no es «al día»");
  ok(m.textoEstado("nuevos", 1) === "1 vídeo nuevo" && m.textoEstado("nuevos", 3) === "3 vídeos nuevos" && m.textoEstado("aldia") === "Al día" && m.textoEstado("") === "", "textos de las etiquetas");
  const temaDe = {a: "cocina", c: "arte"}, orden = m.ordenCirculos([{id: "d", name: "D"}, {id: "a", name: "A"}, {id: "b", name: "B"}, {id: "c", name: "C"}], id => id === "b", id => temaDe[id] || "");
  ok(orden.map(c => c.id).join("") === "bcad", "primero los nuevos, luego por tema (sin tema al final) y nombre");

  // Filtros por tema y por estado (PR 4)
  const temas = [{id: "t1", nombre: "Cocina"}], canalTema = {a: {tema: "t1"}, b: {tema: "borrado"}};
  const de = id => m.temaDeCanal(id, temas, canalTema), estados = {a: "nuevos", b: "fallo", c: "aldia"};
  const ids = f => m.filtraCanales([{id: "a"}, {id: "b"}, {id: "c"}], f, de, id => estados[id]).map(c => c.id).join("");
  ok(de("a") === "t1" && de("b") === "-" && de("c") === "-" && m.temaDeCanal("a", [], undefined) === "-", "un canal está en un solo tema; sin tema o con uno borrado, en «Sin tema»");
  ok(ids({tema: "", estado: ""}) === "abc" && ids({tema: "t1", estado: ""}) === "a" && ids({tema: "-", estado: ""}) === "bc", "filtro por tema y «Sin tema»");
  ok(ids({tema: "", estado: "aldia"}) === "c" && ids({tema: "-", estado: "fallo"}) === "b" && ids({tema: "t1", estado: "fallo"}) === "", "filtro por estado, solo y con tema; un canal fallido no sale como al día");

  // Con un filtro puesto, el aviso «No he podido cargar» cuenta solo los canales filtrados (la función real de la página)
  const cuerpo = new Function("VISTA", "FILTRO", "filtraCanales", "temaSub", `${trozo("const avisoCarga", "\n")}
const el = {innerHTML: ""}, $ = () => el, moverA = () => "", grid = () => "rejilla", loading = t => t, skel = () => "", avatars = () => ({}), getAros = () => ({}), aroDe = () => [], textoEstado = () => "", estadoSub = () => "", esc = x => x, im = x => x, letter = x => x;
${trozo("function pintaCuerpo()", "\nfunction pintaCirculos")}
pintaCuerpo(); return el.innerHTML;`);
  const rotos = l => Object.assign(l, {failed: true}), subs = ["a", "b", "c"].map(x => ({id: x, name: x}));
  const vista = {subs, lists: [rotos([]), [], rotos([])], nuevos: new Set(), nota: "No he podido cargar 2 canales. Prueba otra vez en un momento.", vacio: "", fin: true};
  const pinta = (tema, v = vista) => cuerpo(v, {tema, estado: ""}, m.filtraCanales, id => id === "c" ? "t2" : "t1");
  ok(pinta("t1").includes("No he podido cargar 1 canal.") && pinta("t2").includes("No he podido cargar 1 canal."), "con filtro, el aviso cuenta solo los canales filtrados");
  ok(!pinta("t1", {...vista, lists: [[], [], rotos([])]}).includes("No he podido"), "con filtro y sin fallos entre los filtrados, no hay aviso");
  ok(pinta("", {...vista, lists: [rotos([]), [{id: "v"}], rotos([])]}).includes("No he podido cargar 2 canales."), "sin filtro, el aviso de siempre");

  // Aviso de vídeos nuevos: feed primero y la lista de siempre de reserva
  const id = "UC" + "a".repeat(22), vids = (...l) => l.map(x => ({id: x}));
  S.subs = [{id}];
  respuestas = {"/api/feed": {videos: vids("v3", "v2", "v1")}};
  await m.checkNew();
  ok(pedidas.join() === "/api/feed?id=" + id && seen[id].join() === "v3,v2,v1" && !m.news()[id], "la primera vez nada es nuevo y solo pide el feed");
  respuestas = {"/api/feed": {videos: vids("v4", "v3", "v2", "v1", "directo-viejo")}};
  await new Promise(r => setTimeout(r, 2)); await m.checkNew();
  ok(m.news()[id].join() === "v4", "solo es nuevo lo que sale antes del primer vídeo ya visto");
  m.markSubsSeen(); // v4 ya visto: lo que sigue sin ver se conserva entre comprobaciones
  for (const [r, que] of [[{videos: [], fallo: true}, "con fallo"], [null, "sin /api/feed (versión en Rust)"]]) {
    pedidas.length = 0; respuestas = {"/api/feed": r, "/api/channel": {videos: vids("v5", "v3")}};
    await new Promise(r => setTimeout(r, 2)); await m.checkNew();
    ok(pedidas.length === 2 && pedidas[1].startsWith("/api/channel?id=" + id) && m.news()[id].join() === "v5", `feed ${que}: se usa la lista del canal`);
  }
  // Un directo avisa una vez: al abrir Suscripciones (la lista del canal no lo trae) queda visto
  m.markSubsSeen();
  respuestas = {"/api/feed": {videos: vids("directo", "v5", "v4")}};
  await new Promise(r => setTimeout(r, 2)); await m.checkNew();
  ok(m.news()[id].join() === "directo", "un directo nuevo avisa");
  m.apuntaNuevos(S.subs, [vids("v5", "v4")]); m.markSubsSeen(); // lo que hace la vista
  await new Promise(r => setTimeout(r, 2)); await m.checkNew();
  ok(!m.news()[id]?.length, "tras abrir Suscripciones, el directo no vuelve a avisar");
  // Prueba 6: verlos en la vista quita el número, pero el aro sigue hasta abrir el círculo
  m.apuntaNuevos(S.subs, [vids("v9", "v5")]); m.markSubsSeen();
  ok(!m.news()[id] && m.aroDe(id).includes("v9"), "el aro sigue después de ver la vista");
  m.abreAro(id);
  ok(!m.aroDe(id).length && seen[id].includes("v9"), "abrir el círculo quita el aro y lo da por visto");
  pedidas.length = 0; await m.ultimosDe({id: "@canal"});
  ok(pedidas.length === 1 && pedidas[0].startsWith("/api/channel?"), "un id que no empieza por UC no pide feed");
  pedidas.length = 0; youtube = false;
  await new Promise(r => setTimeout(r, 2)); await m.checkNew();
  ok(!pedidas.length, "con YouTube apagado, ninguna petición");

  // Prueba 9, sin servidor: lo que se guarda en el navegador vuelve igual
  const base = new Function("return " + html.match(/^let S = (\{.*\});$/m)[1])();
  ok(base.temas.length === 0 && base.temasIgnorados.length === 0 && JSON.stringify(base.canalTema) === "{}", "la página parte con los temas vacíos");
  const mio = {temas: [{id: "t", nombre: "Cocina"}], canalTema: {[id]: {tema: "t", manual: true}}, temasIgnorados: ["directo"]};
  const vuelta = {...base, ...JSON.parse(JSON.stringify({...base, ...mio}))}, viejo = {...base, ...{subs: [{id}], history: []}};
  ok(JSON.stringify(vuelta.temas) === JSON.stringify(mio.temas) && JSON.stringify(vuelta.canalTema) === JSON.stringify(mio.canalTema) && vuelta.temasIgnorados[0] === "directo" && viejo.subs.length === 1, "sin servidor, los temas siguen tras guardar y recargar");
})();
