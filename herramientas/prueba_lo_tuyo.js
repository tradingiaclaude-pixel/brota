// Buscar en lo tuyo (diseno/buscar-en-lo-tuyo.md): encuentra, dice dónde está y no pregunta nada a nadie.
// El código de la página con datos inventados; sin navegador ni internet.
const fs = require("fs"), path = require("path");
const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8").replace(/\r/g, "");
const trozo = (desde, hasta) => { const i = html.indexOf(desde), j = html.indexOf(hasta, i); if (i < 0 || j < 0) throw Error("no encuentro " + desde); return html.slice(i, j); };
const codigo = trozo("const norm = ", "\n") + "\n" + trozo("// --- Buscar en lo tuyo", "// --- Modos del algoritmo");
let mal = 0;
const ok = (c, q) => { console.log((c ? "ok: " : "FALLA: ") + q); if (!c) mal++; };
const prohibido = n => () => { throw Error("no debería llamar a " + n); };
function pagina(S, o = {}) {
  const sitio = {ltr: {innerHTML: ""}, ltresto: {hidden: false}}, e = {sitio, estado: null};
  S = {history: [], liked: [], later: [], lists: [], subs: [], ...S};
  const mundo = {S, VIDS: {}, $: id => sitio[id], LANG: "es", CFG: {}, fxOn: () => !!o.infantil, ic: () => "", thumb: () => "", history: {replaceState: s => e.estado = s},
    esc: x => String(x).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;"), fetch: prohibido("fetch"), api: prohibido("api"), save: prohibido("save"), saveSearch: prohibido("saveSearch")};
  return Object.assign(e, new Function(...Object.keys(mundo), codigo + "\nreturn {buscaTuyo, tuyoPinta, tuyoAviso, pon: (q, parte = '') => { LOTUYO = {q, parte}; tuyoPinta(); }};")(...Object.values(mundo)));
}
const v = (id, title, channel = "Canal", t) => ({id, title, channel, t}), ids = l => l.map(x => x.c ? "canal:" + x.c.id : x.v.id).join();

const pan = v("p", "Pan de PUEBLO fácil", "El horno de Ana", 2e12);
const P = pagina({history: [v("viejo", "Pan viejo", "X", 1e12), pan], liked: [pan], later: [v("g", "Guitarra")], lists: [{id: "l", name: "Recetas <b>", items: [pan, v("s", "Sopa", "El horno de Ana")]}, {id: "rota", name: "Rota"}],
  subs: [{id: "UC1", name: "El Horno"}, {id: "UC2"}]});
ok(ids(P.buscaTuyo("facil PÁN")) === "p", "da igual las tildes, las mayúsculas y el orden");
ok(ids(P.buscaTuyo("pan")) === "p,viejo", "lo último, primero");
ok(ids(P.buscaTuyo("pan guitarra")) === "", "tienen que estar todas las palabras");
ok(ids(P.buscaTuyo("horno")) === "canal:UC1,p,s", "mira también el canal y tus suscripciones");
ok(P.buscaTuyo("pueblo").length === 1 && P.buscaTuyo("pueblo")[0].en.map(e => e.k).join() === "historial,liked,listas", "cada vídeo sale una vez, con todos sus sitios");
ok(ids(P.buscaTuyo("horno", "listas")) === "s,p" && ids(P.buscaTuyo("horno", "subs")) === "canal:UC1" && ids(P.buscaTuyo("pan", "later")) === "", "se puede mirar solo en una parte");
ok(!P.buscaTuyo("").length && !P.buscaTuyo("   ").length, "sin palabras no sale nada");
ok(ids(P.buscaTuyo("(.*")) === "", "los símbolos no rompen nada");
P.pon("pueblo"); ok(/Recetas &lt;b>/.test(P.sitio.ltr.innerHTML) && P.sitio.ltresto.hidden && P.estado.lotuyo === "pueblo", "se enseña, con los nombres como texto, y se recuerda al volver atrás");
P.pon(""); ok(P.sitio.ltr.innerHTML === "" && !P.sitio.ltresto.hidden && P.estado === null, "al borrar lo escrito vuelve la Biblioteca de siempre");
P.pon("nada así"); ok(/No tienes nada con esas palabras/.test(P.sitio.ltr.innerHTML) && /#\/search\/nada%20as/.test(P.sitio.ltr.innerHTML), "si no hay nada, lo dice y deja buscar fuera");
ok(/Ya tienes 2 en lo tuyo/.test(P.tuyoAviso("pan")) && P.tuyoAviso("zzz") === "" && /Ya tienes 1 /.test(P.tuyoAviso("sopa")), "en los resultados de siempre dice cuántos tienes");
ok(pagina({history: [pan]}, {infantil: true}).tuyoAviso("pan") === "", "en concentración y perfil infantil no lo dice");
const G = pagina({history: Array.from({length: 5000}, (_, i) => v("v" + i, `Vídeo número ${i} de música canaria`, "Canal " + i % 50))});
const t0 = performance.now(), n = G.buscaTuyo("musica canaria").length, ms = performance.now() - t0;
ok(n === 5000 && ms < 200, `5.000 vídeos en ${Math.round(ms)} ms`);
G.pon("musica"); ok((G.sitio.ltr.innerHTML.match(/<li>/g) || []).length === 60 && /60 primeros/.test(G.sitio.ltr.innerHTML), "enseña 60 y dice que hay más");
console.log(mal ? `${mal} fallos` : "Todo bien"); process.exit(mal ? 1 : 0);
