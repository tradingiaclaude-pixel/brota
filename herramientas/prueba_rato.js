// «Tengo un rato» (diseno/tengo-un-rato.md): la lista cabe en el tiempo, sale de lo tuyo y se acaba.
// El código de la página con datos inventados; sin navegador ni internet.
const fs = require("fs"), path = require("path");
const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8").replace(/\r/g, "");
const trozo = (desde, hasta) => { const i = html.indexOf(desde), j = html.indexOf(hasta, i); if (i < 0 || j < 0) throw Error("no encuentro " + desde); return html.slice(i, j); };
const codigo = trozo("// --- «Tengo un rato»", "// --- Tu mes en Brota") + trozo("function autoNext()", "function pausa(") + trozo("const slim = ", "\n");
let mal = 0;
const ok = (c, q) => { console.log((c ? "ok: " : "FALLA: ") + q); if (!c) mal++; };

const vid = (id, min, mas = {}) => ({id, title: "Vídeo " + id, channel: "Canal " + id, channel_id: "UC" + id, duration: min * 60, ...mas});
function pagina(S, o = {}) {
  const e = {pedidos: 0, avisos: [], sitio: {rato: {innerHTML: "", querySelector: () => null}, rel: {innerHTML: ""}}, dialogo: "", ventana: {}, ido: null, pausas: 0, ...o};
  S = {history: [], liked: [], later: [], lists: [], subs: [], blocked: [], hidden: [], ...S};
  const sessionStorage = {removeItem(k) { delete this[k]; }}, localStorage = {feed: JSON.stringify(o.feed || [])};
  const mundo = {
    S, VIDS: {}, sessionStorage, localStorage, window: e.ventana, WATCHING: null, AUTON: 0, BYAUTO: false,
    getProg: () => o.prog || {}, rules: () => o.reglas || [], ruleOn: () => true, ruleHit: (r, v) => v.title.includes(r.tema),
    ok: v => !S.blocked.includes(v.channel) && !S.hidden.some(x => x.id === v.id), noShorts: l => l.filter(v => v.duration >= 62),
    fOn: k => (o.fuentes || {yt: true, pt: true, ia: true})[k], fxOn: () => !!o.infantil, noche: () => !!o.noche, trial: () => null,
    buildFeed: async () => { e.pedidos++; return o.hecho || []; }, WB: () => ({limit: o.limite || 0}), watchedToday: () => o.vistoHoy || 0, overLimit: () => false,
    $: id => id === "pausa" ? null : e.sitio[id] || (id === "pausaOk" ? e.boton ||= {focus() {}} : null), toast: t => e.avisos.push(t), go: h => e.ido = h,
    esc: x => String(x).replace(/</g, "&lt;"), thumb: () => "", ic: () => "", loading: t => t, prefetch: () => {}, next: () => e.siguiente = e.ventana.NEXT,
    document: {body: {insertAdjacentHTML: (_, h) => e.dialogo = h}}, pausa: () => e.pausas++, pausas: () => true, sano: () => true, larga: () => false,
  };
  const f = new Function(...Object.keys(mundo), "let QUEUE = null;" + codigo + "\nreturn {ratoCands, ratoLlena, ratoSeg, ratoEmpieza, ratoQuita, ratoOtra, ratoLado, ratoDe, autoNext, RATOS, pon: r => RATO = r, lista: () => RATO.l, cola: () => QUEUE, mira: id => WATCHING = id};");
  return Object.assign(e, f(...Object.values(mundo)), {sessionStorage});
}
const suma = l => l.reduce((n, x) => n + x.s, 0), ids = l => l.map(x => x.v.id).join();

(async () => {
  // 1. Nunca se pasa y llena bien, con 300 catálogos al azar (semilla fija)
  let s = 7; const azar = () => (s = (s * 16807) % 2147483647) / 2147483647;
  const p0 = pagina({}); let pasa = 0, flojas = 0, canales = 0, total = 0;
  for (let i = 0; i < 300; i++) for (const min of p0.RATOS) {
    const c = Array.from({length: 40}, (_, n) => ({v: {id: "v" + n, channel: "c" + Math.floor(azar() * 12)}, s: 90 + Math.floor(azar() * 1500)}));
    const l = p0.ratoLlena(c, min * 60), por = {};
    l.forEach(x => por[x.v.channel] = (por[x.v.channel] || 0) + 1);
    total++; if (suma(l) > min * 60) pasa++; if (suma(l) < min * 60 * .8) flojas++; if (Math.max(0, ...Object.values(por)) > 3) canales++;
  }
  ok(pasa === 0, `la lista nunca se pasa del tiempo (${total} listas)`);
  ok(flojas === 0, `con 40 vídeos donde elegir, llena al menos el 80 % (flojas: ${flojas})`);
  ok(canales === 0, "como mucho tres vídeos de un canal");
  ok(p0.ratoLlena([{v: {id: "a"}, s: 7200}], 900).length === 0, "si nada cabe, la lista sale vacía");

  // 2. De dónde salen, y en qué orden
  const medio = vid("medio", 20), S = {history: [medio, vid("visto", 5)], later: [vid("luego", 5), vid("visto", 5)], lists: [{name: "Guitarra", items: [vid("lista", 5)]}]};
  let p = pagina(S, {prog: {medio: {t: 15 * 60, d: 1200, at: 1}}, feed: [vid("feed", 5, {why: "Porque ves X"}), vid("directo", 5, {live_status: "is_live"}), vid("sinduracion", 0), vid("corto", .5)]});
  let c = await p.ratoCands();
  ok(ids(c) === "medio,luego,lista,feed", "a medias, Ver más tarde, tus listas e Inicio, sin lo ya visto, directos, Shorts ni vídeos sin duración: " + ids(c));
  ok(c[0].s === 300, "de lo que dejaste a medias solo cuenta lo que falta");
  ok(c[2].why === "De tu lista «Guitarra»" && c[3].why === "Porque ves X", "cada uno dice por qué está");
  ok(p.pedidos === 0, "con el Inicio ya preparado no se pide nada");
  p = pagina(S, {hecho: [vid("nuevo", 5)]}); c = await p.ratoCands();
  ok(p.pedidos === 1 && ids(c).includes("nuevo"), "sin Inicio preparado, se prepara una vez");
  p = pagina({}, {infantil: true, feed: [vid("demayor", 5)], hecho: [vid("infantil", 5)]});
  ok(ids(await p.ratoCands()) === "infantil", "en el perfil infantil no se usa el Inicio de antes");

  // 3. Lo que manda: bloqueos, reglas, fuentes, noche y límite
  p = pagina({blocked: ["Canal a"], hidden: [vid("b", 5)]}, {feed: [vid("a", 5), vid("b", 5), vid("futbol", 5), vid("d", 5)], reglas: [{tipo: "nada", tema: "futbol"}]});
  ok(ids(await p.ratoCands()) === "d", "sin canales bloqueados, vídeos ocultos ni temas de «Nada de…»");
  p = pagina({later: [vid("a", 5), vid("pt~x~1", 5), vid("ia~y", 5)]}, {fuentes: {yt: false, pt: true, ia: false}});
  ok(ids(await p.ratoCands()) === "pt~x~1", "sin las fuentes apagadas");
  p = pagina({subs: [{id: "UCmio"}]}, {noche: true, feed: [vid("mio", 5), vid("ajeno", 5)]});
  ok(ids(await p.ratoCands()) === "mio", "de noche, del Inicio solo tus suscripciones");
  ok(pagina({}, {limite: 30, vistoHoy: 20 * 60}).ratoSeg(60) === 600 && pagina({}, {limite: 30, vistoHoy: 40 * 60}).ratoSeg(60) === 0 && p0.ratoSeg(60) === 3600, "manda tu límite diario");

  // 4. Cambiar un vídeo y cambiar la lista entera
  p = pagina({later: Array.from({length: 9}, (_, i) => vid("v" + i, 5))}); c = await p.ratoCands();
  p.pon({min: 15, seg: 900, fuera: new Set(), cands: c, l: p.ratoLlena(c, 900)});
  const antes = ids(p.lista()); p.ratoQuita("v7");
  ok(antes === "v8,v7,v6" && !ids(p.lista()).includes("v7") && p.lista().length === 3 && ids(p.lista()).startsWith("v8,v6"), "al quitar uno entra otro que cabe y los demás se quedan");
  const dos = ids(p.lista()); p.ratoOtra();
  ok(!p.lista().some(x => dos.includes(x.v.id)) && !ids(p.lista()).includes("v7"), "«Otra lista» trae otros, y no el que quitaste");
  p.pon({min: 15, seg: 900, fuera: new Set(), cands: c.slice(0, 2), l: c.slice(0, 2)}); p.ratoOtra();
  ok(p.avisos.at(-1) === "No hay más vídeos que quepan", "si no hay más, lo dice");

  // 5. Se acaba
  p.ratoEmpieza();
  const [a, b] = p.cola().ids;
  ok(p.ido === "#/watch/" + a && JSON.parse(p.sessionStorage.rato).ids.length === 2, "empieza por el primero, y una recarga no la pierde");
  p.ratoLado(a); ok(p.ventana.NEXT === b && /1 de 2, quedan 10 min/.test(p.sitio.rel.innerHTML), "al lado se ve por dónde vas y lo que queda");
  p.mira(a); p.autoNext(); ok(p.siguiente === b && !p.pausas, "al acabar uno va al siguiente, sin interrumpir");
  p.ratoLado(b); ok(p.ventana.NEXT === undefined, "después del último no hay siguiente");
  p.siguiente = null; p.mira(b); p.autoNext();
  ok(/Se acabó tu rato/.test(p.dialogo) && p.siguiente === null && !p.cola() && !p.sessionStorage.rato, "al acabar el último Brota se para y olvida la lista");
  p = pagina({}); p.pon({seg: 0, l: [{v: vid("x", 5, {title: "<img onerror=1>"}), why: "", s: 300}], min: 15}); p.ratoEmpieza(); p.ratoLado("x");
  ok(!p.sitio.rel.innerHTML.includes("<img onerror"), "un título con código dentro se enseña como texto");
  console.log(mal ? `${mal} fallos` : "Todo bien"); process.exit(mal ? 1 : 0);
})();
