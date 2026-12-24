// Un canal que llega tarde no tapa la vista a la que ya te has ido (la parte de index.html). Sin navegador ni internet.
const fs = require("fs"), path = require("path");
const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8").replace(/\r/g, "");
const a = html.indexOf("  async channel(m,"), b = html.indexOf("  async curso(m,", a);
if (a < 0 || b < 0) throw Error("no encuentro la vista de canal");
const ok = (c, q) => { if (!c) { console.error("FALLA: " + q); process.exit(1); } console.log("ok: " + q); };

const location = {hash: ""}, boton = {}, titulos = [];
let llega; const fetch = () => new Promise(r => llega = r);
const vista = new Function("location", "fetch", "$", "title", `const S = {subs: []}, skel = () => "cargando", loading = t => t,
  pideTitulos = () => {}, esc = x => x, im = x => x, letter = () => "", fmt = x => x, ic = () => "", grid = () => "vídeos del canal", sinSubs = () => {};
  return ({${html.slice(a, b)}}).channel;`)(location, fetch, () => boton, t => titulos.push(t));
const canal = {ok: true, status: 200, json: async () => ({id: "UCx", name: "Canal X", followers: 1, videos: []})};

(async () => {
  for (const [respuesta, que] of [[canal, "con sus vídeos"], [{ok: false, status: 500}, "con un fallo"]]) {
    const m = {innerHTML: ""}; titulos.length = 0; location.hash = "#/channel/UCx";
    const espera = vista(m, ["UCx"]);
    location.hash = "#/watch/abc"; m.innerHTML = "el vídeo"; llega(respuesta); await espera;
    ok(m.innerHTML === "el vídeo" && !titulos.length, "si ya estás en otra vista, el canal que llega " + que + " no la toca");
  }
  const m = {innerHTML: ""}; location.hash = "#/channel/UCx";
  const espera = vista(m, ["UCx"]); llega(canal); await espera;
  ok(m.innerHTML.includes("Canal X") && m.innerHTML.includes("vídeos del canal"), "si sigues en el canal, se pinta");
})();
