// Mide cómo recomienda y cómo aprende el algoritmo de index.html (diseno/algoritmo-3.8.5.md).
// Un YouTube inventado y personas inventadas de las que se sabe qué les gusta de verdad. Con semilla: mismo código, mismos números. Sin internet.
//   node herramientas/medir_algoritmo.js                          tabla con los perfiles de ajuste
//   node herramientas/medir_algoritmo.js --final                  perfiles y semillas que no se usan para ajustar
//   node herramientas/medir_algoritmo.js --con otro.html          compara index.html con otra versión, también la 3.8.4 con su red neuronal
//   opciones: --semillas 8  --dias 30  --json
const fs = require("fs"), os = require("os"), path = require("path"), {fork} = require("child_process");
const PAGINA = path.join(__dirname, "..", "index.html"), DIA = 864e5, AHORA0 = Date.UTC(2026, 9, 1, 18);
const azar = s => () => { s = s + 0x6D2B79F5 | 0; let t = Math.imul(s ^ s >>> 15, 1 | s); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; };
const hash = (...a) => { let h = 2166136261; for (const c of a.join("|")) h = Math.imul(h ^ c.charCodeAt(0), 16777619); return azar(h)(); };

// --- El algoritmo de verdad, sacado de la página ---
function algoritmo(html, mundo) {
  const trozo = (a, b) => { const i = html.indexOf(a), j = html.indexOf(b, i + 1); if (i < 0 || j < 0) throw Error("no encuentro " + (i < 0 ? a : b)); return html.slice(i, j); };
  const linea = a => trozo(a, "\n") + "\n";
  const codigo = [linea("const norm = "), linea("const VIDEOS_POR_CANAL = "), linea("const WB = "), linea("const noche = "), linea("const fxOn = "),
    trozo("// --- Algoritmo «Para ti»", "let LASTCAND"), "let LASTCAND = [];\n", trozo("function parseRule(", "async function shareAlgo"),
    trozo("const dot = ", "// --- El cálculo pesado"), trozo("let APRENDIENDO = ", "// --- Brota 3.3: el algoritmo es"),
    trozo("const algoHist = ", html.includes("const propuesta = ") ? "const propuesta = " : "const algoAccept = ")].join("\n");
  const M = {fOn: () => true, enTandas: (l, n, f) => Promise.all(l.map(f)), CANAL_A_LA_VEZ: 4, fallo: d => d.videos, exploreList: async () => [], save() {}, route() {}, toast() {}, frenoTiempo: () => false, mediaMin: () => 0, aparte: async (f, ...a) => f(...a), ...mundo};
  return new Function(...Object.keys(M), codigo + "\nreturn {buildFeed, evolve, aprenderAhora, profile, feedPairs, GENES0, genes, rasgos, dot, pickFeed};")(...Object.values(M));
}

// --- El mundo: 24 temas con sus palabras, sus parejas de palabras, sus canales y vídeos nuevos cada día ---
const SIL = "ba be bi bo bu ca co cu da de di do du fa fe fi ga go gu la le li lo lu ma me mi mo mu na ne ni no nu pa pe pi po pu ra re ri ro ru sa se si so su ta te ti to tu va ve vi vo za zo".split(" ");
const GENERICAS = "guia consejos trucos historia completo facil paso casa rapido opinion analisis principiantes errores secretos verdad entrevista resumen gratis curso reto".split(" ");
function mundoNuevo(semilla) {
  const r = azar(semilla * 7919 + 17), de = l => l[r() * l.length | 0], usadas = new Set(GENERICAS);
  const palabra = () => { for (;;) { const p = de(SIL) + de(SIL) + de(SIL); if (!usadas.has(p)) { usadas.add(p); return p; } } };
  const temas = Array.from({length: 24}, (_, t) => ({t, w: Array.from({length: 9}, palabra)}));
  temas.forEach((x, i) => { if (i % 4 === 0) x.w[8] = temas[(i + 9) % 24].w[7]; x.vecinos = [(i + 1) % 24, (i + 23) % 24]; }); // alguna palabra vale para dos temas
  const canales = [], videos = [], porPalabra = new Map();
  temas.forEach(x => { for (let c = 0; c < 9; c++) canales.push({id: "UC" + String(canales.length).padStart(22, "0"), name: palabra() + (c % 3 ? "" : " " + x.w[0]), t: x.t, t2: c % 4 === 1 ? de(x.vecinos) : x.t, fama: Math.pow(10, 2.5 + 3.5 * r()), cal: (r() - .5) * .3, videos: []}); });
  const nuevo = (c, dia) => {
    const t = temas[r() < .8 ? c.t : c.t2], ws = [], par = r() * 3 | 0;
    if (r() < .6) ws.push(t.w[par * 2], t.w[par * 2 + 1]); else ws.push(de(t.w));
    for (let n = 1 + r() * 2 | 0; n--;) ws.push(de(t.w)); for (let n = r() * 4 | 0; n--;) ws.push(de(GENERICAS));
    const cebo = r() < .12, title = [...new Set(ws)].join(" ");
    const v = {id: "v" + videos.length, title: cebo ? title.toUpperCase() + " !!!" : title, channel: c.name, channel_id: c.id, view_count: Math.round(c.fama * Math.exp((r() - .5) * 3)), duration: 240 + r() * 1200 | 0, _t: t.t, _q: c.cal + (r() - .5) * .3 - (cebo ? .3 : 0), _cebo: cebo, _d: dia, _c: c};
    videos.push(v); c.videos.push(v);
    new Set([...v.title.toLowerCase().match(/[a-z]+/g), ...c.name.split(" ")]).forEach(w => porPalabra.get(w)?.push(v) || porPalabra.set(w, [v]));
  };
  canales.forEach(c => { for (let n = 14 + r() * 14 | 0; n--;) nuevo(c, -1 - (r() * 200 | 0)); });
  for (let d = 0; d < 60; d++) canales.forEach(c => r() < .15 && nuevo(c, d));
  const limpia = v => ({id: v.id, title: v.title, channel: v.channel, channel_id: v.channel_id, view_count: v.view_count, duration: v.duration});
  const busca = (q, n, orden, dia) => { // como un buscador: cuántas palabras acierta, algo de fama y algo de ruido, siempre igual para la misma búsqueda
    const ps = [...new Set(q.toLowerCase().normalize("NFD").match(/[a-z]+/g) || [])], pts = new Map();
    ps.forEach(p => (porPalabra.get(p) || []).forEach(v => v._d <= dia && pts.set(v, (pts.get(v) || 0) + 1)));
    return [...pts].map(([v, k]) => [v, orden === "date" ? (k === ps.length ? 1e4 : 0) + v._d : 3 * k / ps.length + Math.log10(v.view_count + 10) * .15 + (v._d > dia - 20 ? .2 : 0) + hash(semilla, q, v.id) * .6]).sort((a, b) => b[1] - a[1]).slice(0, n).map(([v]) => limpia(v));
  };
  const sugiere = q => { // lo que la gente busca junto a eso: del mismo tema y de los vecinos
    const p = q.toLowerCase().split(" ")[0], x = temas.find(t => t.w.includes(p)); if (!x) return [];
    return [...Array(9).keys()].map(i => { const t = i % 3 === 2 ? temas[x.vecinos[i % 2]] : x; return p + " " + t.w[(hash(semilla, q, i) * 8) | 0]; });
  };
  return {temas, canales, videos, busca, sugiere, limpia};
}

// --- Las personas: qué les gusta de verdad (el algoritmo no lo ve) ---
const PERFILES = {
  claros: {nombre: "Gustos claros", n: 2, historia: 60, subs: 4},
  mezclados: {nombre: "Gustos mezclados", n: 7, historia: 90, subs: 8},
  pocos: {nombre: "Pocos datos", n: 3, historia: 4, subs: 0, intereses: 1, visitas: .4},
  cambian: {nombre: "Gustos que cambian", n: 3, historia: 80, subs: 5, cambia: 8},
  subs: {nombre: "Muchas suscripciones", n: 5, historia: 80, subs: 45}};
const FINAL = { // los mismos tipos con otros números: no se han usado para ajustar
  claros: {nombre: "Gustos claros", n: 3, historia: 110, subs: 2, intereses: 1},
  mezclados: {nombre: "Gustos mezclados", n: 9, historia: 140, subs: 12},
  pocos: {nombre: "Pocos datos", n: 2, historia: 8, subs: 1, visitas: .6},
  cambian: {nombre: "Gustos que cambian", n: 4, historia: 120, subs: 8, cambia: 12},
  subs: {nombre: "Muchas suscripciones", n: 4, historia: 50, subs: 70}};

async function vida(html, p, semilla, dias) {
  const W = mundoNuevo(semilla), r = azar(semilla * 104729 + 5), baraja = l => l.map(x => [r(), x]).sort((a, b) => a[0] - b[0]).map(x => x[1]);
  const orden = baraja(W.temas.map(t => t.t)), gusto = (lista) => { const g = new Array(24).fill(0).map(() => .05 + r() * .15); lista.forEach((t, i) => g[t] = .85 - .3 * i / Math.max(1, lista.length)); return g; };
  const antes = gusto(orden.slice(0, p.n)), luego = p.cambia != null ? gusto([orden[0], ...orden.slice(p.n, 2 * p.n - 1)]) : antes;
  const mania = new Map(W.canales.map(c => [c, (r() - .5) * .3]));
  let dia = 0, G = antes, ahora = AHORA0, pet = 0;
  const valor = v => G[v._t] + mania.get(v._c) + v._q, real = id => W.videos[+id.slice(1)], GUSTA = .5;
  const S = {genes: {}, history: [], liked: [], skips: [], hidden: [], shown: [], later: [], lists: [], subs: [], blocked: [], reglas: [], knobs: {}, interests: "", wb: {noche: false}};
  const ve = (v, t) => { // cuánto ve de un vídeo, según lo que le gusta de verdad
    const u = valor(v) + (hash(semilla, v.id, "vis") - .5) * .2, vis = Math.min(1, Math.max(.01, u < .3 ? u * .3 : .15 + (u - .3) * 1.7)), x = {...W.limpia(v), t, vis: +vis.toFixed(2)};
    if (vis * v.duration < 20 || vis < .04) S.skips.push(x); S.history.push(x);
    if (u > .85 && hash(semilla, v.id, "like") < .3) S.liked.push(x);
    if (u < .2 && hash(semilla, v.id, "no") < .15) S.hidden.push(x);
    return vis * v.duration;
  };
  // lo de antes de empezar: casi todo de sus temas, algo suelto
  const viejos = baraja(W.videos.filter(v => v._d < 0)).filter(v => r() < (G[v._t] > .4 ? .9 : .01)).slice(0, p.historia);
  viejos.forEach((v, i) => ve(v, AHORA0 - (p.historia - i) / p.historia * 30 * DIA));
  const favoritos = W.canales.filter(c => antes[c.t] > .4), otros = W.canales.filter(c => antes[c.t] <= .4);
  S.subs = baraja([...baraja(favoritos).slice(0, Math.ceil(p.subs * .6)), ...baraja(otros).slice(0, Math.floor(p.subs * .4))]).map(c => ({id: c.id, name: c.name}));
  S.interests = orden.slice(0, p.intereses || 0).map(t => W.temas[t].w[0]).join(", ");

  const al = azar(semilla * 31 + 3), Mates = Object.create(Math); Mates.random = al; for (const k of Object.getOwnPropertyNames(Math)) if (k !== "random") Mates[k] = Math[k];
  class Fecha extends Date { constructor(...a) { a.length ? super(...a) : super(ahora); } static now() { return ahora; } }
  const A = algoritmo(html, {S, Math: Mates, Date: Fecha,
    search: async (q, n, o) => (pet++, W.busca(q, n, o, dia)),
    api: async u => { pet++; const q = new URLSearchParams(u.split("?")[1]);
      return u.startsWith("/api/suggest") ? W.sugiere(q.get("q")) : {videos: (W.canales.find(c => c.id === q.get("id"))?.videos || []).filter(v => v._d <= dia).sort((a, b) => b._d - a._d).slice(0, +q.get("n")).map(W.limpia)}; }});
  const m = {acierto: [], acierto24: [], orden: [], temas: [], gustos: [], canales: [], repetidos: [], vistos: [], ms: [], aprende: [], peticiones: [], minutos: []}, enseñado = new Map();
  for (dia = 0; dia < dias; dia++) {
    if (dia === p.cambia) G = luego;
    if (hash(semilla, dia, "viene") > (p.visitas || 1)) continue;
    ahora = AHORA0 + dia * DIA + Math.floor(hash(semilla, dia, "hora") * 3 * 36e5); pet = 0;
    const yaVistos = new Set(S.history.map(v => v.id)), t0 = process.hrtime.bigint(), feed = await A.buildFeed(); m.ms.push(Number(process.hrtime.bigint() - t0) / 1e6); m.peticiones.push(pet);
    const ini = feed.slice(0, 24).map(v => real(v.id)); if (!ini.length) { m.acierto.push(0); m.acierto24.push(0); continue; }
    const bueno = v => valor(v) > GUSTA, parte = (l, f) => l.filter(f).length / l.length;
    m.acierto.push(ini.slice(0, 12).filter(bueno).length / 12); m.acierto24.push(ini.filter(bueno).length / 24);
    let bien = 0, pares = 0; ini.forEach((a, i) => ini.slice(i + 1).forEach(b => { const d = valor(a) - valor(b); if (Math.abs(d) > .1) { pares++; bien += d > 0; } })); if (pares) m.orden.push(bien / pares);
    m.temas.push(new Set(ini.map(v => v._t)).size); m.canales.push(new Set(ini.map(v => v._c)).size);
    const suyos = G.map((g, t) => g > .5 ? t : -1).filter(t => t >= 0); m.gustos.push(parte(suyos, t => ini.some(v => v._t === t)));
    m.repetidos.push(parte(ini, v => (enseñado.get(v.id) || 0) >= 3)); m.vistos.push(parte(ini, v => yaVistos.has(v.id)));
    ini.forEach(v => enseñado.set(v.id, (enseñado.get(v.id) || 0) + 1));
    // mira de arriba abajo y abre como mucho 4: decide por el título y el canal, que no lo dicen todo
    let abiertos = 0, seg = 0;
    for (const [i, v] of ini.entries()) {
      if (abiertos >= 4 || hash(semilla, dia, "mira", i) > 1 - i * .025) continue;
      const pinta = G[v._t] + mania.get(v._c) * .7 + (v._cebo ? .12 : 0) + (hash(semilla, v.id, "pinta") - .5) * .3;
      if (hash(semilla, dia, v.id, "abre") < .75 / (1 + Math.exp(-(pinta - .55) * 9))) { abiertos++; seg += ve(v, ahora + abiertos * 6e5); }
    }
    m.minutos.push(seg / 60);
    if (dia % 4 === 3) { const t1 = process.hrtime.bigint(); await A.aprenderAhora(); m.aprende.push(Number(process.hrtime.bigint() - t1) / 1e6); }
  }
  return Object.fromEntries(Object.entries(m).map(([k, l]) => [k, l.reduce((a, b) => a + b, 0) / (l.length || 1)]));
}

async function medir(archivos, {final = false, semillas = 8, dias = 30, hilos = Math.max(1, os.cpus().length - 4)} = {}) { // → {archivo: {perfil: [medidas por semilla]}}
  const P = final ? FINAL : PERFILES, base = final ? 9001 : 101, tareas = [], out = {};
  for (const a of archivos) { out[a] = {}; for (const k in P) { out[a][k] = []; for (let s = 0; s < semillas; s++) tareas.push({a, k, s, p: P[k], semilla: base + s, dias}); } }
  await Promise.all(Array.from({length: Math.min(hilos, tareas.length)}, () => new Promise((ok, mal) => {
    const h = fork(__filename, ["--obrero"]), sigue = () => { const t = tareas.shift(); t ? h.send(t) : (h.kill(), ok()); };
    h.on("message", ({t, r, e}) => { if (e) { h.kill(); return mal(Error(e)); } out[t.a][t.k][t.s] = r; sigue(); }); h.on("error", mal); sigue();
  })));
  return out;
}
const media = (l, k) => l.reduce((s, x) => s + x[k], 0) / l.length;
module.exports = {medir, media, algoritmo, PAGINA, PERFILES, FINAL};

if (process.argv.includes("--obrero")) {
  const html = {}; process.on("message", t => vida(html[t.a] ||= fs.readFileSync(t.a, "utf8").replace(/\r/g, ""), t.p, t.semilla, t.dias).then(r => process.send({t, r}), e => process.send({t, e: e.stack})));
} else if (require.main === module) (async () => {
  const arg = (n, d) => { const i = process.argv.indexOf(n); return i < 0 ? d : process.argv[i + 1]; }, final = process.argv.includes("--final"), otro = arg("--con");
  const archivos = [...(otro ? [path.resolve(otro)] : []), PAGINA], R = await medir(archivos, {final, semillas: +arg("--semillas", 8), dias: +arg("--dias", 30)});
  if (process.argv.includes("--json")) return console.log(JSON.stringify(R));
  const COL = [["acierto", "acierto 12", 100], ["acierto24", "acierto 24", 100], ["orden", "orden", 100], ["gustos", "sus gustos", 100], ["temas", "temas", 1], ["canales", "canales", 1], ["repetidos", "repetidos", 100], ["vistos", "ya vistos", 100], ["peticiones", "peticiones", 1], ["minutos", "minutos", 1], ["ms", "ms Inicio", 1], ["aprende", "ms aprender", 1]];
  console.log(["perfil".padEnd(22), ...COL.map(c => c[1].padStart(11))].join(""));
  for (const k in final ? FINAL : PERFILES) archivos.forEach((a, i) => console.log(((final ? FINAL : PERFILES)[k].nombre + (otro ? i ? " (B)" : " (A)" : "")).padEnd(otro ? 26 : 22) + COL.map(([c, , x]) => (media(R[a][k], c) * x).toFixed(1).padStart(11)).join("")));
  if (otro) for (const k in final ? FINAL : PERFILES) { const d = R[archivos[1]][k].map((x, s) => x.acierto - R[archivos[0]][k][s].acierto); console.log(`${k}: acierto 12 ${(100 * d.reduce((a, b) => a + b, 0) / d.length).toFixed(1)} puntos; gana en ${d.filter(x => x > 0).length} de ${d.length} semillas`); }
})();
