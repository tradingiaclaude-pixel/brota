// El límite diario con un vídeo de PeerTube: su reproductor va en un marco y avisa por mensajes. Sin navegador ni internet.
const fs = require("fs"), path = require("path");
const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8").replace(/\r/g, "");
const funcion = n => { const i = html.indexOf(`function ${n}(`); return i < 0 ? "" : html.slice(i, html.indexOf("\n}", i) + 2); };
const ok = (c, q) => { if (!c) { console.error("FALLA: " + q); process.exit(1); } console.log("ok: " + q); };

const enviados = [], marco = {contentWindow: {postMessage: (m, origen) => enviados.push([JSON.parse(m), origen])}};
let escucha, frame = {innerHTML: "", get firstChild() { return marco; }}, avisos = 0;
const addEventListener = (t, f) => { if (t === "message") escucha = f; };
const salir = funcion("noteSkip");
let ficha = null; const api = async () => ficha;
// Un <video> de mentira: avanza solo si no está en pausa
const video = () => ({currentTime: 0, videoWidth: 640, paused: false, muted: false, oyentes: {}, play() { this.paused = false; }, pause() { this.paused = true; }, addEventListener(t, f) { this.oyentes[t] = f; }});
const cajaIA = () => { let h = "", v = null; return {get innerHTML() { return h; }, set innerHTML(x) { h = x; v = x.startsWith("<video") ? video() : marco; }, get firstChild() { return v; }}; };
const embed = html.includes("let EXT") ? html.slice(html.indexOf("let EXT"), html.indexOf("function playExt(")) : "";
const m = new Function("addEventListener", "$", "esc", "fuenteDe", "overLimit", "limitScreen", "toast", "localStorage", "today", "getWT", "api",
  `let P = null, lastT = null, CONT = 0, CONT_T = 0, SLEEPAT = 0, SLEEPMIN = 0, WATCHING = null; const VIDS = {}, cancelHist = () => {}, trackProgress = () => {}, clearInterval = () => {}, PROGT = 0;
   ${embed} ${salir} ${funcion("playExt")} ${funcion("addWatchTime")}
   return {playExt, addWatchTime, salir: () => typeof noteSkip === "function" && noteSkip(), get P() { return P; }, get EXT() { return EXT; }};`);
const ls = {}, app = m(addEventListener, () => frame, x => x, () => "PeerTube", () => (ls.watchtime ? JSON.parse(ls.watchtime).hoy : 0) >= 10, () => avisos++, () => {}, ls, () => "hoy", () => JSON.parse(ls.watchtime || "{}"), api);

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

// Internet Archive
(async () => {
  const mp4 = "https://archive.org/download/pelicula/pelicula.mp4";
  delete ls.watchtime; avisos = 0;
  ficha = {mp4}; frame = cajaIA(); let fin = 0;
  await app.playExt("ia~pelicula", 30, () => fin++);
  const el = frame.firstChild;
  ok(frame.innerHTML.startsWith("<video") && frame.innerHTML.includes(mp4), "un solo vídeo: el <video> de Brota con el mp4");
  el.oyentes.loadedmetadata(); ok(el.currentTime === 30, "empieza donde se dejó");
  el.onended(); ok(fin === 1, "al acabar pasa al siguiente");
  app.addWatchTime(); el.currentTime += 5; app.addWatchTime();
  ok(visto() === 5, "cuenta lo que se reproduce");
  el.pause(); app.addWatchTime(); app.addWatchTime();
  ok(visto() === 5, "en pausa no cuenta");
  el.play(); el.currentTime += 5; app.addWatchTime();
  ok(visto() === 10 && el.paused && avisos === 1, "al llegar al límite pausa y avisa");
  el.currentTime = 42; el.onerror();
  ok(frame.innerHTML.includes("https://archive.org/embed/pelicula?autoplay=1&start=42") && app.P === null, "si el vídeo falla, el reproductor de Internet Archive en el mismo punto");

  for (const [d, q] of [[{}, "sin un solo mp4"], [null, "si falla la consulta"], [{mp4: "https://otro.example/x.mp4"}, "una dirección que no es de archive.org"]]) {
    ficha = d; frame = cajaIA(); await app.playExt("ia~varios", 0, () => {});
    ok(frame.innerHTML.startsWith("<iframe") && frame.innerHTML.includes("https://archive.org/embed/varios?autoplay=1") && app.P === null, q + ": su reproductor, sin contar");
  }
  ficha = {mp4}; frame = cajaIA(); await app.playExt("ia~pelicula", 0, () => {});
  frame.firstChild.videoWidth = 0; frame.firstChild.oyentes.loadedmetadata();
  ok(frame.innerHTML.startsWith("<iframe"), "sin imagen: su reproductor");

  const vieja = cajaIA(); frame = vieja; const espera = app.playExt("ia~pelicula", 0, () => {}); frame = cajaIA(); await espera;
  ok(vieja.innerHTML === "", "si ya te has ido, no pinta nada");

  frame = cajaIA(); app.playExt("pt~tubo.example~abc", 0, () => {});
  ok(app.EXT !== null, "con PeerTube hay reproductor en marcha");
  app.salir(); ok(app.EXT === null && app.P === null, "al salir del vídeo se olvida el reproductor");
})();
