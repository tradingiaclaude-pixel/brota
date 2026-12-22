// Prueba de enTandas (index.html): pide de 8 en 8 y, si una petición falla, baja a 4 para el resto de la carga, sin reintentar.
// Uso: node herramientas/prueba_tandas.js
const fs = require("fs"), path = require("path"), assert = require("assert");
const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8").replace(/\r/g, "");
const trozo = (desde, hasta) => { const a = html.indexOf(desde), b = html.indexOf(hasta, a); assert(a >= 0 && b > a, "no encuentro " + desde); return html.slice(a, b + hasta.length); };
const {enTandas, fallo, CANAL_A_LA_VEZ} = new Function(
  trozo("async function enTandas", "\n}\n") + trozo("const CANAL_A_LA_VEZ", "\n") + trozo("const fallo =", "\n") + "return {enTandas, fallo, CANAL_A_LA_VEZ};")();

// Lanza enTandas y deja contestar las peticiones de una en una, para contar cuántas hay abiertas a la vez.
async function ensayo(total, falla, respuestaMala) {
  const abiertas = [], pedidas = [], enVuelo = [];
  let terminado = false;
  const todo = enTandas([...Array(total).keys()], CANAL_A_LA_VEZ, k => new Promise(ok => { pedidas.push(k); abiertas.push({k, ok}); }))
    .then(r => (terminado = true, r));
  while (!terminado) {
    await new Promise(setImmediate);
    if (!abiertas.length) continue;
    enVuelo.push(abiertas.length);
    const {k, ok} = abiertas.shift();
    ok(k === falla ? respuestaMala() : [k]);
  }
  return {out: await todo, pedidas, enVuelo};
}

(async () => {
  const bien = await ensayo(20, -1);
  assert.strictEqual(bien.enVuelo[0], 8);
  assert.strictEqual(Math.max(...bien.enVuelo), 8);
  assert.deepStrictEqual(bien.out, [...Array(20).keys()].map(k => [k]));

  for (const [caso, mala] of [["sin respuesta (null)", () => null], ["lista marcada como fallida", () => fallo(null)]]) {
    const r = await ensayo(20, 0, mala);
    assert.strictEqual(r.enVuelo[0], 8, caso);
    // Falla la primera: las que ya estaban abiertas terminan; contestadas esas 8, quedan 4 a la vez.
    assert.strictEqual(r.enVuelo[8], 4, caso + ": " + r.enVuelo);
    assert(r.enVuelo.slice(8).every(n => n <= 4), caso + ": tras el fallo siguen más de 4 a la vez: " + r.enVuelo);
    assert.deepStrictEqual([...r.pedidas].sort((a, b) => a - b), [...Array(20).keys()], caso + ": cada canal se pide una sola vez");
  }
  console.log("OK  enTandas: 8 a la vez, baja a 4 tras un fallo y no reintenta");
})().catch(e => { console.error(e.message || e); process.exit(1); });
