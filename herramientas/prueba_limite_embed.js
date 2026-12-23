// El límite diario con un vídeo de PeerTube: su reproductor va en un marco y avisa por mensajes. Sin navegador ni internet.
const fs = require("fs"), path = require("path");
const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8").replace(/\r/g, "");
const funcion = n => { const i = html.indexOf(`function ${n}(`); return i < 0 ? "" : html.slice(i, html.indexOf("\n}", i) + 2); };
const ok = (c, q) => { if (!c) { console.error("FALLA: " + q); process.exit(1); } console.log("ok: " + q); };

const enviados = [], marco = {contentWindow: {postMessage: (m, origen) => enviados.push([JSON.parse(m), origen])}};
let escucha, frame = {innerHTML: "", get firstChild() { return marco; }}, avisos = 0;
const addEventListener = (t, f) => { if (t === "message") escucha = f; };
const embed = html.includes("let EXT") ? html.slice(html.indexOf("let EXT"), html.indexOf("function playExt(")) : "";
const m = new Function("addEventListener", "$", "esc", "fuenteDe", "overLimit", "limitScreen", "toast", "localStorage", "today", "getWT",
  `let P = null, lastT = null, CONT = 0, CONT_T = 0, SLEEPAT = 0, SLEEPMIN = 0; ${embed} ${funcion("playExt")} ${funcion("addWatchTime")}
   return {playExt, addWatchTime};`);
const ls = {}, app = m(addEventListener, () => frame, x => x, () => "PeerTube", () => (ls.watchtime ? JSON.parse(ls.watchtime).hoy : 0) >= 10, () => avisos++, () => {}, ls, () => "hoy", () => JSON.parse(ls.watchtime || "{}"));

app.playExt("pt~tubo.example~abc", 0, () => {});
ok(frame.innerHTML.includes("https://tubo.example/videos/embed/abc?autoplay=1&api=1&"), "el marco de PeerTube pide los mensajes");
ok(!!escucha, "Brota escucha al reproductor");
const llega = (data, source = marco.contentWindow, origin = "https://tubo.example") => escucha({source, origin, data: JSON.stringify(data)});
llega({method: "peertube::__ready", params: {type: "publish-request", publish: []}});
ok(enviados[0]?.[0].params.type === "publish-reply" && enviados[0][1] === "https://tubo.example", "contesta al saludo solo a ese servidor");
const estado = (position, playbackState) => llega({method: "peertube::playbackStatusUpdate", params: {position, playbackState}});
const visto = () => JSON.parse(ls.watchtime || '{"hoy":0}').hoy;

estado(0, "playing"); app.addWatchTime(); estado(5, "playing"); app.addWatchTime();
ok(visto() === 5, "cuenta lo que se reproduce");
estado(5, "paused"); app.addWatchTime(); app.addWatchTime();
ok(visto() === 5, "en pausa no cuenta");
escucha({source: {}, origin: "https://tubo.example", data: JSON.stringify({method: "peertube::playbackStatusUpdate", params: {position: 9}})});
llega({method: "peertube::playbackStatusUpdate", params: {position: 9}}, marco.contentWindow, "https://otro.example");
app.addWatchTime();
ok(visto() === 5, "no hace caso a otra ventana ni a otro servidor");
estado(10, "playing"); app.addWatchTime();
ok(visto() === 10 && avisos === 1 && enviados.at(-1)[0].method === "peertube::pause", "al llegar al límite pausa y avisa");

frame.innerHTML = ""; app.playExt("ia~pelicula", 0, () => {});
estado(20, "playing"); app.addWatchTime();
ok(visto() === 10, "al pasar a Internet Archive deja de escuchar al anterior");
