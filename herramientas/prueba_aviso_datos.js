// Si Brota no puede leer o guardar tus datos, lo dice. Servidor de verdad sobre datos inventados y el código de la página; sin navegador ni internet.
const fs = require("fs"), path = require("path"), os = require("os"), crypto = require("crypto"), {spawn} = require("child_process");
const raiz = path.join(__dirname, "..");
const html = fs.readFileSync(path.join(raiz, "index.html"), "utf8").replace(/\r/g, "");
const trozo = (desde, hasta) => { const i = html.indexOf(desde), j = html.indexOf("\n", html.indexOf(hasta, i)); return html.slice(i, j); };
const guardar = trozo("const local = () =>", "}).catch(");
const c0 = html.indexOf("async function loadConfig()"), carga = html.slice(c0, html.indexOf("\n}", c0) + 2);
const arranque = html.split("\n").find(l => l.startsWith("loadConfig().then("));
let mal = 0;
const ok = (c, q) => { console.log((c ? "ok: " : "FALLA: ") + q); if (!c) mal++; };

const espera = ms => new Promise(r => setTimeout(r, ms));
function servidor(casa) {
  const p = spawn(process.env.PYTHON || (process.platform === "win32" ? "python" : "python3"),
    ["-X", "utf8", "-c", "import server\nh=server.make_server(0)\nprint('PUERTO',h.server_address[1],flush=True)\nh.serve_forever()"],
    {cwd: raiz, env: {...process.env, BROTA_HOME: casa}, stdio: ["ignore", "pipe", "ignore"]});
  return new Promise((bien, falla) => { let t = ""; p.stdout.on("data", d => { const m = /PUERTO (\d+)/.exec(t += d); if (m) bien({p, url: "http://127.0.0.1:" + m[1]}); }); p.on("exit", c => falla(new Error("el servidor se cerró: " + c))); });
}

// La página, lo justo: carga de la configuración, arranque y guardado
function pagina(url, cookie) {
  const avisos = [], pedidos = [];
  const f = (u, o = {}) => { pedidos.push((o.method || "GET") + " " + u); return fetch(url + u, {...o, headers: {...o.headers, ...(cookie ? {Cookie: cookie} : {})}}); };
  const api = new Function("fetch", "toast", "localStorage", `
    let S = {subs: [], history: [], interests: "", rev: 0}, CFG = {google: "", me: null, admin: false};
    const nada = () => {}, algGuardar = nada, algCargar = nada, route = nada, setNoShorts = nada, miClave = async () => {}, chatBadge = nada, novedades = nada, exploreList = nada, checkNew = nada;
    const conId = () => true, cleanInterests = x => x, $ = () => ({}), setTimeout = nada, setInterval = nada;
    ${guardar}
    ${carga}
    return {abrir: () => ${arranque.replace(/;\s*$/, "")}, guardar: () => save(), S: () => S};`)(f, (t, err) => avisos.push({t, err}), {});
  return {...api, avisos, pedidos};
}

const TOKEN = "t".repeat(32), SUB = "persona-inventada";
const cuenta = {sub: SUB, name: "Prueba", email: "prueba@example.com"};
const sano = {interests: "pan", history: [{id: "abcdefghijk", title: "Pan", channel: "C", t: 1}], rev: 3, claude: false};
const pon = (casa, n, x) => { fs.mkdirSync(path.dirname(path.join(casa, n)), {recursive: true}); fs.writeFileSync(path.join(casa, n), typeof x === "string" ? x : JSON.stringify(x)); };
const suyo = "usuarios/" + crypto.createHash("sha256").update(SUB).digest("hex").slice(0, 20) + ".json";
const sesion = casa => { pon(casa, "sesiones.json", {[crypto.createHash("sha256").update(TOKEN).digest("hex")]: SUB}); pon(casa, "usuarios.json", {[SUB]: cuenta}); pon(casa, suyo, sano); };
const CORTADO = '{"history": [{"id": "abc';
const leer = a => /No he podido leer/.test(a.t) && a.err, noGuarda = a => /No he podido guardar/.test(a.t) && a.err;

async function caso(nombre, prepara, mira, cookie) {
  const casa = fs.mkdtempSync(path.join(os.tmpdir(), "brota-aviso-"));
  pon(casa, "datos.json", sano);
  prepara(casa);
  const {p, url} = await servidor(casa);
  try { await mira(pagina(url, cookie), casa, p); }
  catch (e) { ok(false, nombre + ": " + e.message); }
  finally { p.kill(); await espera(200); fs.rmSync(casa, {recursive: true, force: true, maxRetries: 5}); }
}

async function roto(nombre, archivo, prepara, cookie) {
  await caso(nombre, casa => { prepara(casa); }, async (pg, casa) => {
    await pg.abrir();
    ok(pg.avisos.some(leer), nombre + ": al abrir avisa de que no ha podido leer");
    ok(!("error" in pg.S()), nombre + ": la respuesta de error no se mezcla con tus datos");
    const antes = fs.statSync(path.join(casa, archivo)).isFile() ? fs.readFileSync(path.join(casa, archivo), "utf8") : null;
    pg.avisos.length = 0;
    await pg.guardar();
    ok(pg.avisos.some(noGuarda), nombre + ": al guardar avisa de que no ha podido guardar");
    ok(antes === null || fs.readFileSync(path.join(casa, archivo), "utf8") === antes, nombre + ": el archivo se queda como estaba");
  }, cookie);
}

(async () => {
  for (const [nombre, cookie, prepara] of [["datos sanos", "", () => {}], ["cuenta sana", "brota=" + TOKEN, sesion]])
    await caso(nombre, prepara, async pg => {
      await pg.abrir();
      await pg.guardar();
      ok(!pg.avisos.length, nombre + ": ningún aviso al abrir ni al guardar");
      ok(pg.S().history.length === 1 && pg.S().rev === 4, nombre + ": lee y guarda");
    }, cookie);

  await roto("datos.json cortado", "datos.json", casa => pon(casa, "datos.json", CORTADO));
  // una carpeta con ese nombre no se puede abrir ni en Windows ni en Linux: como un archivo sin permiso de lectura
  await roto("datos.json sin permiso de lectura", "datos.json", casa => { fs.rmSync(path.join(casa, "datos.json")); fs.mkdirSync(path.join(casa, "datos.json")); });
  for (const archivo of ["sesiones.json", "usuarios.json", suyo])
    await roto(archivo + " cortado con la sesión iniciada", archivo, casa => { sesion(casa); pon(casa, archivo, CORTADO); }, "brota=" + TOKEN);

  await caso("se arregla con Brota abierto", casa => pon(casa, "datos.json", CORTADO), async (pg, casa) => {
    await pg.abrir();
    pon(casa, "datos.json", {...sano, rev: 0});
    await pg.guardar();
    ok(!pg.pedidos.some(x => x.startsWith("POST")) && JSON.parse(fs.readFileSync(path.join(casa, "datos.json"), "utf8")).history.length === 1,
      "lo que no se ha leído no se pisa con una página vacía");
  });

  await caso("se estropea después de abrir", () => {}, async (pg, casa) => {
    await pg.abrir();
    pon(casa, "datos.json", CORTADO);
    await pg.guardar();
    ok(pg.avisos.some(noGuarda), "si falla solo al guardar, también avisa");
  });

  await caso("Brota se cierra", () => {}, async (pg, casa, p) => {
    await pg.abrir();
    p.kill(); await espera(300);
    await pg.guardar();
    ok(pg.avisos.some(noGuarda), "sin respuesta del servidor, también avisa");
  });
  process.exit(mal ? 1 : 0);
})();
