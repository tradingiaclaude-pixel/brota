// El algoritmo de Brota. Uso: node herramientas/prueba_algoritmo.js
// Saca las funciones de index.html y las prueba con datos inventados: no abre la app ni toca datos de nadie.
// Comprueba que aprende y recomienda con los pesos y que lo guardado por versiones con red neuronal se abre sin perder nada.
const fs = require("fs"), path = require("path"), assert = require("assert"), vm = require("vm");
const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8").replace(/\r\n/g, "\n");
const linea = inicio => { const l = html.split("\n").find(x => x.startsWith(inicio)); assert(l, "falta en index.html: " + inicio); return l; };
const trozo = html.slice(html.indexOf("\nconst dot = "), html.indexOf("\nconst algoBack = ")) + "\n" + linea("const algoBack = ");
const NOMBRES = ["dot", "guardaInicio", "parejasDe", "feedPairs", "partir", "conSemilla", "aprender", "fuenteObrero", "algoHist", "algoAccept", "algoReject", "algoOpc", "evolve", "algoSet", "algoBack", "propuesta", "genes"];

// 0. Todo el guion de la página compila (un nombre repetido dejaba la app en blanco)
new Function(html.slice(html.indexOf("<script>") + 8, html.lastIndexOf("</script>")));
console.log("OK  la página compila");

const SEMILLA = s => () => { let t = s += 0x6D2B79F5; t = Math.imul(t ^ t >>> 15, t | 1); t ^= t + Math.imul(t ^ t >>> 7, t | 61); return ((t ^ t >>> 14) >>> 0) / 4294967296; }; // azar con semilla: repetible

function mundo() { // un Brota de mentira: solo lo que usa el algoritmo
  const S = {history: [], liked: [], skips: [], hidden: [], later: [], lists: [], shown: [], genes: {}, knobs: {}}, estado = {freno: false, prueba: null, reloj: null};
  const stubs = {S, KNOBS: {}, profile: () => ({ch: {}}), rasgos: () => Array(8).fill(0), sano: () => !S.genes.sinSano, trial: () => estado.prueba, performance: {now: () => estado.reloj ? estado.reloj() : performance.now()},
    save: () => {}, toast: () => {}, route: () => {}, mediaMin: () => 0, frenoTiempo: () => estado.freno, simFeed: () => [], localStorage: {}};
  const src = "const conSemilla = " + SEMILLA + ";\n" + linea("const GENES0 = ") + "\n" + linea("const genes = ") + trozo + "\nreturn {" + NOMBRES.join(", ") + "};";
  return {S, estado, ...new Function(...Object.keys(stubs), src)(...Object.values(stubs))};
}

// Gusto inventado: gusta lo del canal que ves
const gusta = f => f[0] > .5;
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

  // 2b. La Biblioteca (parejas sin Inicio) nunca mide, aunque haya pocos Inicios
  const par = t => [Array(8).fill(1), Array(8).fill(0), 1, t];
  assert(M.partir([par(1), par(2), par(3)], Array.from({length: 40}, () => par(0))).test.every(p => p[3]), "se mide con la Biblioteca");
  const soloBib = mundo(), v = i => ({id: "b" + i, title: "x", channel: "c"});
  soloBib.S.liked = Array.from({length: 10}, (_, i) => v(i)); soloBib.S.hidden = Array.from({length: 10}, (_, i) => v(100 + i)); await soloBib.evolve();
  assert(soloBib.S.genes.t && !soloBib.S.genes.curva && soloBib.S.genes.acierto === undefined, "apunta un acierto sin haber medido");
  console.log("OK  la Biblioteca no mide");

  // 2c. La Biblioteca solo entrena: tampoco elige entre candidatos. Sin Inicios con los que validar no cambia nada
  const M2c = mundo(); inicios(M2c, 30, 1000, 2);
  const bib = Array.from({length: 40}, () => par(0)), Pb = M2c.partir(M2c.feedPairs(), bib);
  assert([...Pb.valid, ...Pb.test].every(p => p[3]), "la Biblioteca elige o mide"); assert.strictEqual(Pb.bTrain.length, 40);
  const solo = mundo(); solo.S.liked = soloBib.S.liked; solo.S.hidden = soloBib.S.hidden; await solo.evolve();
  assert.deepStrictEqual(Object.keys(solo.S.genes).sort(), ["bib", "parejas", "t"], "con solo Biblioteca cambia pesos, meta o nivel: " + Object.keys(solo.S.genes));
  console.log("OK  la Biblioteca solo entrena");

  // 2d. El Worker ejecuta las mismas funciones: con la misma semilla, el mismo resultado
  const M2d = mundo(); inicios(M2d, 30, 1000, 2);
  const Q = M2d.partir(M2d.feedPairs(), []), meta = {sigma: .3, pm: .2, lambda: .01};
  const pedido = {cur: M2d.genes(), M: meta, M2: meta, train: Q.train, valid: Q.valid, cTrain: Q.cTrain, bTrain: Q.bTrain};
  const azar = Math.random, conAzar = f => { Math.random = M2d.conSemilla(9); try { return f(); } finally { Math.random = azar; } };
  let salida; const hilo = vm.createContext({postMessage: x => { salida = JSON.stringify(x); }}); hilo.self = hilo;
  vm.runInContext(M2d.fuenteObrero(), hilo); hilo.semilla = vm.runInContext("(" + SEMILLA + ")(9)", vm.createContext({})); vm.runInContext("Math.random = semilla", hilo);
  hilo.onmessage({data: {f: "aprender", args: [pedido], sano: true}});
  assert.strictEqual(salida, JSON.stringify(conAzar(() => M2d.aprender(pedido))));
  console.log("OK  en segundo plano sale lo mismo");

  // 2e. Si borras o cambias el algoritmo mientras calcula, ese resultado no se aplica
  const M2e = mundo(); inicios(M2e, 30, 1000, 2);
  const vuelta = M2e.evolve(); M2e.S.genes = {}; await vuelta;
  assert.deepStrictEqual(M2e.S.genes, {});
  console.log("OK  lo borrado no vuelve");

  // 2f. Sin aprender, apagado o probando el de otra persona a media vuelta: no se aplica
  for (const [nombre, poner] of [["sin aprender", X => X.algoOpc("sinAprender", true)], ["apagado", X => X.algoOpc("apagado", true)]]) {
    const B = mundo(); inicios(B, 60, 1000, 1); const v = B.evolve(); poner(B); await v;
    assert(!B.S.genes.w && !B.S.genes.curva, "se aplica tras ponerlo a media vuelta: " + nombre);
  }
  console.log("OK  los interruptores mandan también a media vuelta");

  // 3. Aprende solo con los pesos y recomienda mejor lo que gusta
  const palabras = f => f[1] > .5; // gusta lo que los pesos de fábrica casi no miran
  M = mundo(); inicios(M, 60, 1000, 1, palabras); await M.evolve();
  let G = M.S.genes;
  assert(G.w && G.curva.at(-1).a > G.antes && !("red" in G) && !("nuevo" in G), JSON.stringify([G.w, G.antes, G.acierto]));
  assert(M.dot(G.w, [0, 1, 0, 0, 0, 0, 0, 0]) > M.dot(G.w, [1, 0, 0, 0, 0, 0, 0, 0]), "no pone por delante lo que gusta");
  console.log(`OK  aprende con los pesos: del ${Math.round(G.antes * 100)} % al ${Math.round(G.curva.at(-1).a * 100)} %`);

  // 4. Datos guardados por una versión con red neuronal: se abren, se usan los pesos y lo de la red sigue ahí intacto
  const red = {H: 2, mu: Array(8).fill(.5), sd: Array(8).fill(1), W1: [Array(8).fill(.1), Array(8).fill(-.1)], b1: [0, 0], W2: [.3, -.3]};
  const w0 = [1.5, .6, .5, .3, .5, 1.2, 1, .8];
  const antiguo = () => JSON.parse(JSON.stringify({w: w0, red, sinRed: false, nuevo: {estado: "activo", version: 2, ultimo: {a: .6, b: .7}}, meta: {sigma: .3, pm: .2, lambda: .01, nnH: 10, nnLr: .07}, nivel: 3,
    curva: [{t: 1, a: .6, red: false}, {t: 2, a: .7, red: true}], hist: [{n: 1, w: w0, t: 1, de: "De fábrica"}, {n: 2, w: w0, red, t: 2, de: "Automejora con red neuronal: del 60 % al 70 % de acierto con 300 parejas apartadas"}]}));
  M = mundo(); M.S.genes = antiguo(); inicios(M, 60, 1000, 1, palabras);
  assert.deepStrictEqual(M.genes(), w0);
  await M.evolve(); G = M.S.genes; const ya = antiguo();
  for (const k of ["red", "sinRed", "nuevo"]) assert.deepStrictEqual(G[k], ya[k], "se ha tocado " + k);
  assert.strictEqual(G.meta.nnH, 10); assert.strictEqual(G.meta.nnLr, .07);
  assert.deepStrictEqual(G.hist.slice(0, 2), ya.hist); assert.deepStrictEqual(G.curva.slice(0, 2), ya.curva);
  M.algoBack(1); M.algoBack(2); M.algoSet([1, 1, 1, 1, 1, 1, 1, 1], "otra", true);
  assert.deepStrictEqual(M.S.genes.red, ya.red); assert.deepStrictEqual(M.S.genes.hist[1], ya.hist[1]); assert.deepStrictEqual(M.S.genes.nuevo, ya.nuevo);
  console.log("OK  los datos de antes se abren y no se pierde nada");

  // 5. Con «Mejora automática» apagada solo lo propone, y una propuesta antigua que contaba con la red no se puede aceptar
  M = mundo(); M.S.genes = {manual: true}; inicios(M, 60, 1000, 1, palabras); await M.evolve();
  assert(M.propuesta() && !M.S.genes.w, "no propone");
  const pendiente = JSON.stringify(M.S.genes);
  M.algoAccept(); assert(M.S.genes.w && !M.S.genes.prop);
  M.S.genes = JSON.parse(pendiente); M.algoReject(); assert(!M.S.genes.prop && !M.S.genes.w);
  M.S.genes = {manual: true, prop: {w: [3, 0, 0, 0, 0, 0, 0, 0], red, nuevo: true, antes: .5, despues: .9}};
  assert(!M.propuesta()); M.algoAccept(); assert(!M.S.genes.w, "acepta una propuesta que contaba con la red");
  console.log("OK  con permiso: propone y tú decides");
})().catch(e => { console.error("FALLA", e.message); process.exit(1); });
