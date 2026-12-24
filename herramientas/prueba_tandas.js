// Prueba de enTandas (index.html): pide de 8 en 8 y, si una petición falla, baja a 4 para el resto de la carga, sin reintentar.
// Uso: node herramientas/prueba_tandas.js
const fs = require("fs"), path = require("path"), assert = require("assert");
const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8").replace(/\r/g, "");
const trozo = (desde, hasta) => { const a = html.indexOf(desde), b = html.indexOf(hasta, a); assert(a >= 0 && b > a, "no encuentro " + desde); return html.slice(a, b + hasta.length); };
const {enTandas, fallo, CANAL_A_LA_VEZ, VIDEOS_POR_CANAL} = new Function(
  trozo("async function enTandas", "\n}\n") + trozo("const CANAL_A_LA_VEZ", "\n") + trozo("const fallo =", "\n") + trozo("const VIDEOS_POR_CANAL", "\n") + "return {enTandas, fallo, CANAL_A_LA_VEZ, VIDEOS_POR_CANAL};")();

// Lanza enTandas y deja contestar las peticiones de una en una, para contar cuántas hay abiertas a la vez.
async function ensayo(total, falla, respuestaMala) {
  const abiertas = [], pedidas = [], enVuelo = [];
  let terminado = false;
  const todo = enTandas([...Array(total).keys()], CANAL_A_LA_VEZ, k => new Promise(ok => { pedidas.push(k); abiertas.push({k, ok}); }))
    .then(r => (terminado = true, r));
  while (!terminado) {
    await new Promise(setImmediate);
    if (!abiertas.length) continue;
    enVuelo.push(abiertas.length);
    const {k, ok} = abiertas.shift();
    ok(k === falla ? respuestaMala() : [k]);
  }
  return {out: await todo, pedidas, enVuelo};
}

(async () => {
  const bien = await ensayo(20, -1);
  assert.strictEqual(bien.enVuelo[0], 8);
  assert.strictEqual(Math.max(...bien.enVuelo), 8);
  assert.deepStrictEqual(bien.out, [...Array(20).keys()].map(k => [k]));

  for (const [caso, mala] of [["sin respuesta (null)", () => null], ["lista marcada como fallida", () => fallo(null)]]) {
    const r = await ensayo(20, 0, mala);
    assert.strictEqual(r.enVuelo[0], 8, caso);
    // Falla la primera: las que ya estaban abiertas terminan; contestadas esas 8, quedan 4 a la vez.
    assert.strictEqual(r.enVuelo[8], 4, caso + ": " + r.enVuelo);
    assert(r.enVuelo.slice(8).every(n => n <= 4), caso + ": tras el fallo siguen más de 4 a la vez: " + r.enVuelo);
    assert.deepStrictEqual([...r.pedidas].sort((a, b) => a - b), [...Array(20).keys()], caso + ": cada canal se pide una sola vez");
  }
  // Avisos: miran todas las suscripciones de 8 en 8, como mucho cada 30 minutos y solo con la app a la vista.
  const subs = [...Array(45).keys()].map(k => ({id: "c" + k}));
  const pedidos = [], documento = {hidden: false};
  let abiertas = 0, maximo = 0, ahora = 1e12;
  const api = async p => { pedidos.push(p); maximo = Math.max(maximo, ++abiertas); await new Promise(setImmediate); abiertas--; return {videos: [{id: "v" + p}]}; };
  const avisos = new Function("S", "api", "document", "Date", "fOn", "getSeen", "putSeen", "paintBadge", "enTandas", "fallo", "CANAL_A_LA_VEZ", "VIDEOS_POR_CANAL", "location", "CFG",
    trozo("let NEWS = {}", "  } finally { comprobando = false; }\n}\n") + "return checkNew;")(
    {subs}, api, documento, {now: () => ahora}, () => true, () => ({}), () => {}, () => {}, enTandas, fallo, CANAL_A_LA_VEZ, VIDEOS_POR_CANAL, {hash: "#/"}, {guest: false});
  await avisos();
  assert.strictEqual(pedidos.length, 45, "los avisos miran todos los canales, no solo 30");
  assert.strictEqual(maximo, 8);
  ahora += 29 * 60e3; await avisos();
  assert.strictEqual(pedidos.length, 45, "antes de 30 minutos no se vuelve a pedir");
  ahora += 60e3; documento.hidden = true; await avisos();
  assert.strictEqual(pedidos.length, 45, "con la app oculta no se pide");
  documento.hidden = false; await avisos();
  assert.strictEqual(pedidos.length, 90);
  // Invitado (otro equipo o la web) con más de 100 canales: el servidor le da 40 peticiones por minuto entre
  // feed, búsqueda y vídeo. Los avisos no pueden gastarlas, o después no puede buscar ni abrir un vídeo.
  let cupo = 40;
  const vistos = [];
  const apiInvitado = async p => { if (/^\/api\/(search|video|stream|feed)\?/.test(p) && cupo-- <= 0) return null; vistos.push(p); return {videos: [{id: "v"}]}; };
  const uc = [...Array(150).keys()].map(k => ({id: "UC" + String(k).padStart(22, "0")}));
  const avisosInvitado = new Function("S", "api", "document", "Date", "fOn", "getSeen", "putSeen", "paintBadge", "enTandas", "fallo", "CANAL_A_LA_VEZ", "VIDEOS_POR_CANAL", "location", "CFG",
    trozo("let NEWS = {}", "  } finally { comprobando = false; }\n}\n") + "return checkNew;")(
    {subs: uc}, apiInvitado, {hidden: false}, {now: () => 1e12}, () => true, () => ({}), () => {}, () => {}, enTandas, fallo, CANAL_A_LA_VEZ, VIDEOS_POR_CANAL, {hash: "#/"}, {guest: true});
  await avisosInvitado();
  assert.strictEqual(vistos.filter(p => p.startsWith("/api/channel?")).length, 150, "el invitado también tiene avisos de todos sus canales");
  assert(await apiInvitado("/api/video?id=abcdefghijk"), "tras los avisos, el invitado aún puede abrir un vídeo");
  // El servidor guarda cada canal por el número de vídeos pedido: todos deben pedir el mismo, o se pide dos veces.
  assert(pedidos.every(p => p.endsWith("&n=" + VIDEOS_POR_CANAL)), pedidos[0]);
  const numeros = [...html.matchAll(/\/api\/channel\?id=\$\{encodeURIComponent\(c\.id\)\}&n=([^`]*)`/g)].map(m => m[1]);
  assert(numeros.length >= 5, "no encuentro las peticiones de canal: " + numeros);
  assert.deepStrictEqual([...new Set(numeros)], ["${VIDEOS_POR_CANAL}"], "peticiones de canal con distinto número: " + numeros);
  // Vista «Suscripciones»: solo cuenta como visto lo que se ha llegado a enseñar.
  const vista = async (n, sales) => {
    const lugar = {hash: "#/subs"}, r = {innerHTML: "", insertAdjacentHTML() {}};
    let vistos = 0, ensenados = [];
    const todos = [...Array(n).keys()].map(k => ({id: "c" + k}));
    const pide = async p => { if (sales) lugar.hash = "#/"; await new Promise(setImmediate); return {videos: [{id: "v", channel_id: p}]}; };
    const subsVista = new Function("S", "api", "location", "$", "grid", "markSubsSeen", "title", "brotaEnSubs", "ic", "CFG", "fOn", "loading", "skel", "NEWS", "apuntaNuevos", "paintBadge", "enTandas", "fallo", "CANAL_A_LA_VEZ", "VIDEOS_POR_CANAL", "ANDROID",
      trozo("const avisoCarga", "\n") + "let comprobado = 0; const ponOrden = () => {}, circulos = () => '', pintaCirculos = () => {}, fillAvatars = () => {}, avatars = () => ({}), LISTA_MAL = {}, FECHAS = {}, CADA_AVISO = 0, fechaDe = async () => ({}); const getAros = () => ({}), aroDe = () => [], estadoCirculo = () => '', textoEstado = () => '', temaDeCanal = () => '-'; " + trozo("// Chips de tema y de estado", "CSS.escape(foco)}\"]`)?.focus({preventScroll: true});\n}\n") + "return ({" + trozo("  async subs(m) {", "\n  },\n") + "}).subs;")(
      {subs: todos}, pide, lugar, () => r, l => (ensenados = l, ""), () => vistos++, () => {}, () => {}, () => "", {}, () => true, () => "", () => "", {}, () => {}, () => {}, enTandas, fallo, CANAL_A_LA_VEZ, VIDEOS_POR_CANAL, false);
    await subsVista({});
    return {vistos, ensenados};
  };
  assert.strictEqual((await vista(20, true)).vistos, 0, "si sales antes de que cargue, los avisos no se dan por vistos");
  const muchos = await vista(200, false);
  assert.strictEqual(muchos.vistos, 1);
  assert.strictEqual(muchos.ensenados.length, 200, "con 200 canales se enseña al menos un vídeo de cada uno");
  console.log("OK  enTandas: 8 a la vez, baja a 4 tras un fallo y no reintenta; avisos de todos los canales cada 30 min");
})().catch(e => { console.error(e.message || e); process.exit(1); });
