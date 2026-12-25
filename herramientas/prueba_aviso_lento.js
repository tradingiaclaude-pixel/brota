// El aviso de «el vídeo está tardando» en el reproductor propio. Sin navegador ni internet.
const fs = require("fs"), path = require("path");
const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8").replace(/\r/g, "");
const i = html.indexOf("function playVideo("), playVideo = html.slice(i, html.indexOf("\n}", i) + 2);
const ok = (c, q) => { if (!c) { console.error("FALLA: " + q); process.exit(1); } console.log("ok: " + q); };

let video, fuente = "", puesto = "", veces = 0, pendientes = [], enviado = null;
const boton = {}, document = {hidden: false};
const nuevo = () => ({readyState: 0, currentTime: 0, paused: true, play: () => Promise.resolve(), pause() {}, oyentes: {}, addEventListener(t, f) { (this.oyentes[t] ||= []).push(f); }, avisa(t) { (this.oyentes[t] || []).forEach(f => f()); }});
const frame = {set innerHTML(x) { puesto = ""; veces++; fuente = x; video = nuevo(); video.nextSibling = x.includes("<audio") ? nuevo() : null; }, get firstChild() { return video; },
  contains: v => v === video, insertAdjacentHTML: (_, h) => puesto += h};
const $ = id => id === "frame" ? frame : id === "lento" ? (puesto ? {remove: () => puesto = ""} : null) : id === "reintenta" ? boton : null;
const fn = new Function("$", "document", "localStorage", "setTimeout", "fetch", "setInterval", "clearInterval", "performance",
  `let P, EXT, lastT, PROGT, HQ = "1080"; const getProg = () => ({}), ext = () => false, sponsorSkip = () => {}, toast = () => {}, dur = x => x, autoNext = () => {}, trackProgress = () => {}, addWatchTime = () => {};
   ${playVideo}; return playVideo;`)($, document, {}, f => pendientes.push(f), (u, o) => { enviado = [u, JSON.parse(o.body)]; return Promise.resolve(); }, () => 0, () => {}, {now: () => 0});
const pasan10s = () => pendientes.splice(0).forEach(f => f());

fn("abcdefghijk");
document.hidden = true; pasan10s();
ok(!puesto && pendientes.length === 1, "con la ventana oculta no avisa y vuelve a mirar después");
document.hidden = false; pasan10s();
ok(puesto.includes("está tardando") && puesto.includes("Reintentar"), "a los 10 s sin imagen lo dice y deja reintentar");
const antes = fuente.match(/src="[^"]*"/g);
boton.onclick();
ok(antes.length === 2 && fuente.match(/src="[^"]*"/g).every((s, i) => s !== antes[i]), "Reintentar pide direcciones nuevas: con las mismas el navegador seguiría esperando");
ok(veces === 2 && !puesto, "Reintentar vuelve a pedir el vídeo");
video.readyState = 4; video.avisa("loadeddata"); video.avisa("playing"); video.avisa("playing");
pasan10s();
ok(!puesto, "con el vídeo en marcha no hay aviso");
ok(enviado && enviado[0] === "/api/fase" && enviado[1].ms === 0 && enviado[1].oculta === false, "apunta cuánto ha tardado en verse");
