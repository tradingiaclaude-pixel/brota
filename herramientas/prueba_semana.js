// «Tu semana» (diseno/tu-semana.md): minutos por tema y por fuente, y «Más» y «Menos» como reglas normales.
// El código de la página con datos inventados; sin navegador ni internet.
const fs = require("fs"), path = require("path");
const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8").replace(/\r/g, "");
const trozo = (desde, hasta) => { const i = html.indexOf(desde), j = html.indexOf(hasta, i); if (i < 0 || j < 0) throw Error("no encuentro " + desde); return html.slice(i, j); };
const codigo = ["const norm = ", "const STOP = ", "const words = ", "const fuenteDe = "].map(x => trozo(x, ";\n") + ";\n").join("") + trozo("function parseRule(", "const rules = ") + trozo("// En qué se fue la semana", "function semana()");
let mal = 0;
const ok = (c, q) => { console.log((c ? "ok: " : "FALLA: ") + q); if (!c) mal++; };
const AHORA = Date.now(), dia = 864e5;
function pagina(S, topKw, o = {}) {
  const e = {avisos: [], guardados: 0};
  S = {history: [], liked: [], reglas: [], genes: {}, ...S};
  const mundo = {S, profile: () => ({topKw}), fxOn: () => !!o.infantil, trial: () => o.prueba, save: () => e.guardados++, toast: t => e.avisos.push(t), tr: x => x, localStorage: {removeItem() {}},
    esc: x => String(x).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;")};
  return Object.assign(e, new Function(...Object.keys(mundo), codigo + "\nreturn {temasTuyos, semanaEn, semanaCorrige, semanaTemas, parseRule};")(...Object.values(mundo)), {S});
}
const boton = tema => ({dataset: {tema}, parentElement: {querySelectorAll: () => []}}), reglas = P => P.S.reglas.map(r => r.src).join("|");
const v = (id, title, min, vis, d = 1) => ({id, title, duration: min * 60, vis, t: AHORA - d * dia});

let P = pagina({history: [v("viejo", "Pan al horno antiguo", 100, 1, 8), v("a", "Pan al Horno fácil", 20, .5), v("b", "Música de timple", 10, 1), v("pt~x~1", "Algo de música", 30, 1), v("ia~z", "Película", 60, .5), v("c", "Sin dato", 10, undefined), v("d", "En directo", 0, 1)]}, ["pan horno", "musica"]);
const S = P.semanaEn(AHORA), suma = l => Math.round(l.reduce((n, x) => n + x[1], 0));
ok(JSON.stringify(S.temas) === JSON.stringify([["música", 40], ["pan al horno", 10], ["", 30]]), "minutos por tema, de más a menos y «Otros» al final: " + JSON.stringify(S.temas));
ok(JSON.stringify(S.fuentes) === JSON.stringify([["PeerTube", 30], ["Internet Archive", 30], ["YouTube", 20]]), "minutos por fuente");
ok(suma(S.temas) === suma(S.fuentes) && suma(S.temas) === 80, "los dos suman lo mismo, y solo cuentan 7 días");
ok(S.sin === 2 && /Faltan 2 vídeos sin ese dato/.test(P.semanaTemas()), "dice cuántos no ha podido contar");
ok(P.temasTuyos().map(t => t.name).join() === "pan al horno,música", "los temas salen escritos como en los títulos");

P.semanaCorrige(boton("música"), "menos");
ok(reglas(P) === "Menos música" && P.parseRule("Menos música").tema === "musica" && P.guardados === 1, "«Menos» pone una regla que Brota entiende");
ok(/class="chip on" aria-pressed="true" data-tipo="menos" data-tema="música"/.test(P.semanaTemas()), "y el botón queda marcado");
P.semanaCorrige(boton("música"), "mas"); ok(reglas(P) === "Más música", "«Más» la cambia: nunca las dos a la vez");
P.semanaCorrige(boton("música"), "mas"); ok(reglas(P) === "" && P.avisos.at(-1) === "Regla quitada", "pulsar otra vez la quita");
P.S.reglas = [{src: "Hoy, más música", t: 1}, {src: "Nada de música después de las 22:00", t: 2}]; P.semanaCorrige(boton("música"), "mas"); P.semanaCorrige(boton("música"), "mas");
ok(reglas(P) === "Hoy, más música|Nada de música después de las 22:00", "las reglas que escribiste tú con fecha u hora no se tocan");
P.S.reglas = Array.from({length: 30}, (_, i) => ({src: "Más tema" + i, t: 1})); P.semanaCorrige(boton("música"), "mas");
ok(P.S.reglas.length === 30 && /30 reglas/.test(P.avisos.at(-1)), "con 30 reglas avisa y no pierde ninguna");

ok(!/Qué cree Brota/.test(pagina({history: P.S.history}, ["pan"], {infantil: true}).semanaTemas() + pagina({}, ["pan"], {prueba: {de: "Ana"}}).semanaTemas() + pagina({genes: {apagado: true}}, ["pan"]).semanaTemas()), "sin corrección en perfil infantil, probando otro algoritmo o con el tuyo apagado");
ok(pagina({}, []).semanaTemas() === "", "sin datos no enseña nada");
ok(!/racha|récord|meta |semana pasada/i.test(P.semanaTemas()), "sin rachas, metas ni comparaciones");
console.log(mal ? `${mal} fallos` : "Todo bien"); process.exit(mal ? 1 : 0);
