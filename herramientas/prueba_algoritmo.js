// El algoritmo de index.html (diseno/algoritmo-3.8.5.md): acierta lo que debe con personas inventadas, y sigue diciendo la verdad.
// Sin navegador ni internet. Con semilla: los mismos números cada vez.  node herramientas/prueba_algoritmo.js [otro index.html]
const fs = require("fs"), path = require("path"), {medir, media, algoritmo, PAGINA} = require("./medir_algoritmo.js");
const F = path.resolve(process.argv[2] || PAGINA), html = fs.readFileSync(F, "utf8").replace(/\r/g, ""), DIA = 864e5;
let mal = 0; const ok = (c, q) => { console.log((c ? "ok: " : "FALLA: ") + q); if (!c) mal++; };
const T0 = new Date(2026, 9, 1, 18).getTime(), v = (id, title, channel, dias = 1, vis = .9) => ({id, title, channel, t: T0 - dias * DIA, vis});
function casa(datos, ahora = T0) { // la página con un buscador que contesta a todo y apunta qué le piden
  const S = {genes: {}, history: [], liked: [], skips: [], hidden: [], shown: [], later: [], lists: [], subs: [], blocked: [], reglas: [], knobs: {}, interests: "", wb: {}, ...JSON.parse(JSON.stringify(datos))}, pide = [];
  class Fecha extends Date { constructor(...a) { a.length ? super(...a) : super(ahora); } static now() { return ahora; } }
  const lista = (q, n) => Array.from({length: n}, (_, i) => ({id: `${q}-${i}`, title: `${q} cosa${i}`, channel: ["Ana", "Luis", "Nunca vista"].includes(q) ? q : i < 2 ? "Ana" : `Canal ${q} ${i}`, view_count: 1000}));
  return {S, pide, A: algoritmo(html, {S, Date: Fecha, search: async (q, n) => (pide.push(q), lista(q, n)), api: async u => { pide.push(u); return u.includes("suggest") ? [] : {videos: lista(decodeURIComponent(u.split("id=")[1].split("&")[0]), 5)}; }})};
}
(async () => {
  const historial = []; for (let i = 0; i < 40; i++) historial.push(i % 2 ? v("p" + i, `pan horno receta${i % 5}`, "Ana", 1 + i / 4) : v("g" + i, `guitarra acordes tema${i % 6}`, "Luis", 1 + i / 4));
  const D = {history: historial, subs: [{id: "UCx", name: "Nunca vista"}]};

  let C = casa(D); await C.A.buildFeed(); const uno = C.pide.filter(q => !q.startsWith("/api"));
  C = casa(D, T0 + 36e5); await C.A.buildFeed(); ok(C.pide.filter(q => !q.startsWith("/api")).join() === uno.join(), "el mismo día busca siempre lo mismo: no pide de más a YouTube");
  const dias = new Set(); for (let d = 0; d < 6; d++) { C = casa(D, T0 + d * DIA); await C.A.buildFeed(); dias.add(C.pide.filter(q => !q.startsWith("/api")).join()); ok(C.pide.length <= 18, `día ${d + 1}: ${C.pide.length} peticiones, 18 como mucho`); }
  ok(dias.size > 1, "y de un día a otro cambia");
  ok(!uno.some(q => /pan|horno|receta/.test(q) && /guitarra|acordes|tema/.test(q)), "no junta en una búsqueda palabras de gustos distintos");

  const razones = []; for (let d = 0; d < 8; d++) { C = casa(D, T0 + d * DIA); razones.push(...(await C.A.buildFeed()).map(x => x.why)); }
  ok(razones.includes("De tus suscripciones") && razones.some(w => /^Porque ves (Ana|Luis)$/.test(w)) && razones.some(w => /^Porque te gusta/.test(w)), "salen los motivos de siempre");
  ok(!razones.some(w => /^Porque ves Nunca vista/.test(w)), "«Porque ves…» solo nombra canales que has visto");
  ok(razones.filter(w => /^Porque te gusta/.test(w)).every(w => historial.some(h => h.title.includes(w.match(/«(.+)»/)[1].split(" ")[0]))), "«Porque te gusta…» solo nombra palabras de lo que ves");

  C = casa({liked: [v("x", "ceramica torno", "Eva")]}); ok((await C.A.buildFeed()).length > 0, "con un solo «Me gusta» ya hay Inicio");
  C = casa({interests: "ajedrez"}); ok((await C.A.buildFeed()).length > 0 && C.pide.includes("ajedrez"), "con solo un interés escrito, también");
  C = casa({...D, interests: "ajedrez", reglas: [{src: "Más timple", t: T0}, {src: "Nada de pan", t: T0}]}); let f = await C.A.buildFeed();
  ok(f.some(x => x.why === "Por tu regla «Más timple»") && !f.some(x => /pan/.test(x.title)), "las reglas mandan y se citan");
  ok(C.pide.includes("ajedrez"), "los intereses se buscan siempre");
  C = casa({...D, wb: {focus: true}, interests: "ajedrez"}); await C.A.buildFeed(); ok(C.pide.join() === "ajedrez" || C.pide.every(q => !/pan|guitarra/.test(q)), "en concentración, solo tus intereses");
  C = casa({...D, genes: {apagado: true}}); ok((await C.A.buildFeed()).every(x => /^Algoritmo apagado/.test(x.why)), "apagado, no recomienda");
  const viejo = {...D, genes: {w: [1, 1, 1, 1, 1, 1, 1, 1], red: {a: 1}, hist: [{n: 1, w: [1], t: 1, de: "x"}]}, otra: {x: 1}}; C = casa(viejo); await C.A.buildFeed();
  ok(JSON.stringify(C.S.genes) === JSON.stringify(viejo.genes) && C.S.otra.x === 1 && C.S.history.length === 40, "los datos guardados se quedan como estaban, también los de la red neuronal antigua");

  // La medida: muy por encima de lo que acertaba la 3.8.4 (81,8 85,1 91,0 66,0 90,4 con 20 semillas). Un margen ancho, para que solo salte si se rompe
  const R = (await medir([F], {semillas: 20}))[F], minimo = {claros: 84.5, mezclados: 87, pocos: 89, cambian: 69, subs: 91};
  for (const k in minimo) { const a = 100 * media(R[k], "acierto"); ok(a >= minimo[k], `${k}: acierta ${a.toFixed(1)} de 100 (mínimo ${minimo[k]})`); }
  for (const k in minimo) ok(media(R[k], "vistos") === 0 && media(R[k], "canales") >= 14 && media(R[k], "temas") >= 4.3 && media(R[k], "peticiones") <= 18, `${k}: nada ya visto, 14 canales o más y pocas peticiones`);
  console.log(mal ? `${mal} fallos` : "Todo bien"); process.exit(mal ? 1 : 0);
})();
