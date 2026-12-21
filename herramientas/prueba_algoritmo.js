// Algoritmo nuevo a prueba (docs/designs/algoritmo-3.8.2.md). Uso: node herramientas/prueba_algoritmo.js
// Saca las funciones de index.html y las prueba con parejas inventadas: no abre la app ni toca datos de nadie.
// Comprueba el medidor y el crecimiento; no demuestra que recomiende mejor a una persona real.
const fs = require("fs"), path = require("path"), assert = require("assert");
const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8").replace(/\r\n/g, "\n");
const linea = inicio => { const l = html.split("\n").find(x => x.startsWith(inicio)); assert(l, "falta en index.html: " + inicio); return l; };
const trozo = html.slice(html.indexOf("\nconst dot = "), html.indexOf("\nconst algoBack = ")) + "\n" + linea("const algoBack = ");
const NOMBRES = ["dot", "guardaInicio", "parejasDe", "feedPairs", "partir", "redNueva", "redCrecer", "redCrece", "redOut", "repaso", "conSemilla", "accRed", "medirNuevo", "apartados", "probarNuevo", "evolve", "algoSet", "algoBack", "genes"];

// 0. Todo el guion de la página compila (un nombre repetido dejaba la app en blanco)
new Function(html.slice(html.indexOf("<script>") + 8, html.lastIndexOf("</script>")));
console.log("OK  la página compila");

function mundo() { // un Brota de mentira: solo lo que usa el algoritmo
  const S = {history: [], liked: [], skips: [], hidden: [], later: [], lists: [], shown: [], genes: {}, knobs: {}}, estado = {freno: false};
  const stubs = {S, KNOBS: {}, profile: () => ({ch: {}}), rasgos: () => Array(8).fill(0), sano: () => !S.genes.sinSano, trial: () => null,
    save: () => {}, toast: () => {}, route: () => {}, mediaMin: () => 0, frenoTiempo: () => estado.freno, simFeed: () => [], localStorage: {}};
  const src = linea("const GENES0 = ") + "\n" + linea("const genes = ") + trozo + "\nreturn {" + NOMBRES.join(", ") + "};";
  return {S, estado, ...new Function(...Object.keys(stubs), src)(...Object.values(stubs))};
}

// Gusto inventado que los pesos sueltos no pueden aprender: gusta lo que tiene una de las dos cosas, pero no las dos
const gusta = f => (f[0] > .5) !== (f[1] > .5);
function inicios(M, n, desde, semilla, gusto = gusta) {
  const rnd = M.conSemilla(semilla);
  for (let i = 0; i < n; i++) {
    const v = Array.from({length: 24}, (_, j) => [`v${semilla}_${i}_${j}`, Array.from({length: 8}, () => +rnd().toFixed(3))]);
    const vistos = v.filter(([, f]) => gusto(f, rnd));
    M.S.history.push(...vistos.map(([id]) => ({id, vis: 1})));
    M.S.shown.push({t: desde + i, v});
  }
}

(async () => {
  let M = mundo();
  // 1. Se guardan 150 Inicios y los antiguos se quedan tal cual
  let shown = [{t: 1, v: [["viejo", [1, 0, 0, 0, 0, 0, 0, 0]]]}];
  for (let i = 0; i < 148; i++) shown = M.guardaInicio(shown, [{id: "a", f: [1 / 3, 0, 0, 0, 0, 0, 0, 0]}]);
  assert.strictEqual(shown.length, 149); assert.deepStrictEqual(shown[0], {t: 1, v: [["viejo", [1, 0, 0, 0, 0, 0, 0, 0]]]});
  for (let i = 0; i < 5; i++) shown = M.guardaInicio(shown, [{id: "b", f: Array(8).fill(0)}]);
  assert.strictEqual(shown.length, 150); assert.strictEqual(shown.at(-2).v[0][0], "b");
  console.log("OK  150 Inicios");

  // 2. Partir por Inicio: ninguno cae en dos lados y se aparta lo más reciente
  inicios(M, 30, 1000, 2);
  const P = M.partir(M.feedPairs(), []), ts = l => new Set(l.map(p => p[3]));
  for (const [a, b] of [[P.train, P.valid], [P.train, P.test], [P.valid, P.test]]) assert(![...ts(a)].some(t => ts(b).has(t)), "un Inicio en dos lados");
  assert(Math.min(...ts(P.test)) > Math.max(...ts(P.valid)) && Math.min(...ts(P.valid)) > Math.max(...ts(P.train)));
  console.log("OK  Inicios enteros apartados");

  // 3. Crecer no cambia ninguna predicción y para en 16
  const rnd = M.conSemilla(3), X = Array.from({length: 50}, () => Array.from({length: 8}, rnd)), R = M.redNueva(4, X, rnd), antes = X.map(f => M.redOut(R, f));
  for (let i = 0; i < 10; i++) M.redCrecer(R, rnd);
  assert.strictEqual(R.H, 16); assert.deepStrictEqual(X.map(f => M.redOut(R, f)), antes);
  console.log("OK  crece sin cambiar lo que predice, tope 16");

  // 4. Repaso: mitad de los 20 Inicios recientes y mitad de lo anterior
  const todo = M.feedPairs(), recientes = new Set([...ts(todo)].sort((a, b) => a - b).slice(-20)), mezcla = M.repaso(todo, [], M.conSemilla(1));
  assert.strictEqual(mezcla.filter(p => recientes.has(p[3])).length, mezcla.length / 2);
  console.log("OK  repaso a medias");

  // 5. Misma semilla, mismo modelo; la red de partida no se toca
  const W = M.genes(), base = M.redNueva(4, X, M.conSemilla(5)), copia = JSON.stringify(base);
  assert.deepStrictEqual(M.redCrece(todo, [], W, base), M.redCrece(todo, [], W, base)); assert.strictEqual(JSON.stringify(base), copia);
  console.log("OK  semilla fija");

  // 6. El intervalo: dos modelos iguales no se distinguen
  const lista = M.S.shown.map(s => M.parejasDe([s])).filter(p => p.length), uno = {w: W, red: null};
  assert.strictEqual(M.medirNuevo(lista, uno, uno).bajo, 0);
  console.log("OK  iguales no ganan");

  // 7. La prueba hacia delante, semillas 1 a 5 (la 1 es la del modelo que se instala)
  for (let semilla = 1; semilla <= 5; semilla++) {
    M = mundo(); inicios(M, 60, 1000, semilla);
    await M.probarNuevo();
    const N = M.S.genes.nuevo;
    assert(N.corte && N.red && N.estado === "reuniendo datos" && !M.S.genes.w, "el corte no cambia quién manda");
    inicios(M, 19, N.corte + 1, semilla + 100);
    await M.probarNuevo();
    assert.strictEqual(M.S.genes.nuevo.inicios, 19); assert(!M.S.genes.w && !M.S.genes.red, "con pocos datos no entra");
    inicios(M, 11, N.corte + 100, semilla + 200);
    M.estado.freno = true; const quieto = JSON.stringify(M.S.genes); await M.probarNuevo(); assert.strictEqual(JSON.stringify(M.S.genes), quieto, "con freno no se toca nada");
    M.estado.freno = false;
    await M.probarNuevo();
    const G = M.S.genes, u = G.nuevo.ultimo;
    console.log(`    semilla ${semilla}: actual ${(u.a * 100).toFixed(1)} %, nuevo ${(u.b * 100).toFixed(1)} %, extremo bajo ${(u.bajo * 100).toFixed(1)}, ${G.nuevo.estado}, ${N.red.H} neuronas`);
    assert.strictEqual(u.inicios, 20); assert(u.parejas >= 300);
    assert.strictEqual(G.nuevo.estado, "activo"); assert.deepStrictEqual(G.red, N.red, "se instala el mismo modelo medido");
    // volver a la versión anterior lo apaga y pide un corte nuevo
    M.algoBack(1); assert(!M.S.genes.red && M.S.genes.nuevo.estado === "no mejora" && !M.S.genes.nuevo.corte);
  }
  console.log("OK  gana en el mundo inventado y se puede volver atrás");

  // 8. Sin nada que aprender (se elige al azar) no entra
  M = mundo(); const nada = (f, r) => r() < .1;
  inicios(M, 60, 1000, 7, nada); await M.probarNuevo(); inicios(M, 40, M.S.genes.nuevo.corte + 1, 8, nada); await M.probarNuevo();
  assert.strictEqual(M.S.genes.nuevo.estado, "no mejora"); assert(!M.S.genes.w && !M.S.genes.red);
  await M.probarNuevo(); assert(M.S.genes.nuevo.corte, "otro intento con un corte nuevo");
  console.log("OK  si no gana, sigue el actual");

  // 9. Con «Mejora automática» apagada solo lo propone
  M = mundo(); M.S.genes = {manual: true}; inicios(M, 60, 1000, 1); await M.probarNuevo(); inicios(M, 30, M.S.genes.nuevo.corte + 1, 101); await M.probarNuevo();
  assert(M.S.genes.prop?.nuevo && !M.S.genes.red);
  console.log("OK  con permiso: lo propone y no lo pone");

  // 10. El actual sigue funcionando y, con el nuevo activo, la red crece sobre la suya
  M = mundo(); inicios(M, 60, 1000, 9); M.S.genes = {nuevo: {estado: "activo", version: 1}};
  let t0 = Date.now(); M.evolve(); assert.strictEqual(M.S.genes.nuevo.estado, "activo"); assert(M.S.genes.curva.length);
  console.log(`OK  evolve con el nuevo activo (${Date.now() - t0} ms)`);

  // Tiempos con el tope de datos (150 Inicios), para ver si bloquea la pantalla
  M = mundo(); inicios(M, 150, 1000, 11);
  t0 = Date.now(); M.redCrece(M.feedPairs(), [], M.genes(), null); const tn = Date.now() - t0;
  t0 = Date.now(); M.evolve(); const tv = Date.now() - t0;
  console.log(`    150 Inicios, ${M.feedPairs().length} parejas: entrenar el nuevo ${tn} ms; vuelta completa del actual ${tv} ms; guardado ${Math.round(JSON.stringify(M.S.shown).length / 1024)} KB`);
})().catch(e => { console.error("FALLA", e.message); process.exit(1); });
