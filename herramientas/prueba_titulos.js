// La parte de index.html que cambia los títulos en su sitio y marca los canales que no han cargado. Sin navegador ni internet.
const fs = require("fs"), path = require("path");
const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8").replace(/\r/g, "");
const trozo = (desde, hasta) => html.slice(html.indexOf(desde), html.indexOf("\n", html.indexOf(hasta)));
const codigo = trozo("const api = (path)", "  relojTitulos = 0; pideTitulos();") + "\n}\n" + trozo("const fallo = d =>", "const fallo = d =>");
const ok = (c, q) => { if (!c) { console.error("FALLA: " + q); process.exit(1); } console.log("ok: " + q); };

const h3 = {a: {textContent: "Original a"}, b: {textContent: "Original b"}}, pedidas = [], relojes = [], VIDS = {a: {title: "Original a"}};
let titulos = null;
const fetch = async url => {
  pedidas.push(url);
  const cuerpo = url.startsWith("/api/titulos") ? titulos : {videos: [{id: "a", title: "Original a", tp: true}, {id: "b", title: "Original b", tp: true}]};
  return {ok: cuerpo != null, json: async () => cuerpo};
};
const document = {querySelectorAll: s => [h3[s.match(/data-v="(\w+)"/)[1]]]};
const m = new Function("fetch", "document", "VIDS", "setTimeout", codigo + "\nreturn {api, fallo, traeTitulos, TITULOS, porTraducir};")(fetch, document, VIDS, f => relojes.push(f));

(async () => {
  const d = await m.api("/api/channel?id=x&n=8");
  ok(pedidas[0].endsWith("&luego=1") && d.videos.length === 2, "las listas se piden sin esperar a los títulos");
  titulos = {t: {a: "Titre a"}, p: ["b"]};
  await relojes.shift()();
  ok(h3.a.textContent === "Titre a" && VIDS.a.title === "Titre a" && h3.b.textContent === "Original b", "cambia solo el título que ha llegado");
  ok(d.videos.map(v => v.id).join() === "a,b" && relojes.length === 1 && m.porTraducir.has("b"), "no reordena y vuelve a preguntar por el que falta");
  titulos = null;
  await relojes.shift()();
  ok(h3.b.textContent === "Original b" && !m.porTraducir.size && !relojes.length, "si falla la petición, se queda el original y no insiste");
  ok(m.fallo(null).failed && m.fallo({fallo: true, videos: []}).failed, "un canal que no ha cargado queda marcado como fallido");
  ok(!m.fallo({videos: []}).failed && !m.fallo({cortado: true, videos: [{id: "a"}]}).failed, "un canal vacío de verdad o cortado con vídeos, no");
})();
