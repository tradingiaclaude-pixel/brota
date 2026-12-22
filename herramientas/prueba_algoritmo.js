// Algoritmo nuevo a prueba (docs/designs/algoritmo-3.8.2.md). Uso: node herramientas/prueba_algoritmo.js
// Saca las funciones de index.html y las prueba con parejas inventadas: no abre la app ni toca datos de nadie.
// Comprueba el medidor y el crecimiento; no demuestra que recomiende mejor a una persona real.
const fs = require("fs"), path = require("path"), assert = require("assert"), vm = require("vm");
const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8").replace(/\r\n/g, "\n");
const linea = inicio => { const l = html.split("\n").find(x => x.startsWith(inicio)); assert(l, "falta en index.html: " + inicio); return l; };
const trozo = html.slice(html.indexOf("\nconst dot = "), html.indexOf("\nconst algoBack = ")) + "\n" + linea("const algoBack = ");
const NOMBRES = ["dot", "guardaInicio", "parejasDe", "feedPairs", "partir", "redNueva", "redCrecer", "redCrece", "redOut", "repaso", "conSemilla", "accRed", "medirNuevo", "apartados", "probarNuevo", "aprender", "fuenteObrero", "algoAccept", "algoReject", "algoOpc", "evolve", "algoSet", "algoBack", "genes"];

// 0. Todo el guion de la página compila (un nombre repetido dejaba la app en blanco)
new Function(html.slice(html.indexOf("<script>") + 8, html.lastIndexOf("</script>")));
console.log("OK  la página compila");

function mundo() { // un Brota de mentira: solo lo que usa el algoritmo
  const S = {history: [], liked: [], skips: [], hidden: [], later: [], lists: [], shown: [], genes: {}, knobs: {}}, estado = {freno: false, prueba: null, reloj: null};
  const stubs = {S, KNOBS: {}, profile: () => ({ch: {}}), rasgos: () => Array(8).fill(0), sano: () => !S.genes.sinSano, trial: () => estado.prueba, performance: {now: () => estado.reloj ? estado.reloj() : performance.now()},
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
  assert.deepStrictEqual(Object.keys(solo.S.genes).sort(), ["bib", "parejas", "t"], "con solo Biblioteca cambia pesos, red, meta o nivel: " + Object.keys(solo.S.genes));
  console.log("OK  la Biblioteca solo entrena");

  // 2d. El Worker ejecuta las mismas funciones: con la misma semilla, el mismo resultado
  const M2d = mundo(); inicios(M2d, 30, 1000, 2);
  const Q = M2d.partir(M2d.feedPairs(), []), meta = {sigma: .3, pm: .2, lambda: .01};
  const pedido = {cur: M2d.genes(), M: meta, M2: meta, red: null, activo: false, train: Q.train, valid: Q.valid, cTrain: Q.cTrain, bTrain: Q.bTrain};
  const azar = Math.random, conAzar = f => { Math.random = M2d.conSemilla(9); try { return f(); } finally { Math.random = azar; } };
  let salida; const hilo = vm.createContext({postMessage: x => { salida = JSON.stringify(x); }}); hilo.self = hilo;
  vm.runInContext(M2d.fuenteObrero(), hilo); hilo.semilla = vm.runInContext("(" + M2d.conSemilla + ")(9)", vm.createContext({})); vm.runInContext("Math.random = semilla", hilo);
  hilo.onmessage({data: {f: "aprender", args: [pedido], sano: true}});
  assert.strictEqual(salida, JSON.stringify(conAzar(() => M2d.aprender(pedido))));
  console.log("OK  en segundo plano sale lo mismo");

  // 2e. Si borras o cambias el algoritmo mientras calcula, ese resultado no se aplica
  const M2e = mundo(); inicios(M2e, 30, 1000, 2);
  const vuelta = M2e.evolve(); M2e.S.genes = {}; await vuelta;
  assert.deepStrictEqual(M2e.S.genes, {});
  console.log("OK  lo borrado no vuelve");

  // 2f. Borrar mientras mide un nuevo que no gana: no vuelve nada, tampoco las cifras de la medida
  const azaroso = (f, r) => r() < .1, M2f = mundo(); inicios(M2f, 60, 1000, 7, azaroso); await M2f.probarNuevo(); inicios(M2f, 40, M2f.S.genes.nuevo.corte + 1, 8, azaroso);
  const midiendo = M2f.probarNuevo(); M2f.S.genes = {}; M2f.S.shown = []; M2f.S.history = []; await midiendo;
  assert.deepStrictEqual(M2f.S.genes, {}, "vuelve algo de lo borrado al medir");
  console.log("OK  lo borrado no vuelve al medir");

  // 2g. Sin aprender, apagado o probando el de otra persona: ni se entrena ni se instala nada
  for (const [nombre, poner] of [["sin aprender", X => X.algoOpc("sinAprender", true)], ["apagado", X => X.algoOpc("apagado", true)], ["prueba", X => { X.estado.prueba = {de: "otra persona"}; }]]) {
    const A = mundo(); inicios(A, 60, 1000, 1); poner(A); await A.probarNuevo();
    assert(!A.S.genes.nuevo, "entrena con " + nombre);
    const B = mundo(); inicios(B, 60, 1000, 1); const v = B.evolve(); poner(B); await v; await B.probarNuevo();
    assert(!B.S.genes.nuevo, "entrena tras ponerlo a media vuelta: " + nombre);
    const C = mundo(); inicios(C, 60, 1000, 1); const corte = C.probarNuevo(); poner(C); await corte;
    assert(!C.S.genes.nuevo, "guarda el corte con " + nombre);
    const D = mundo(); inicios(D, 60, 1000, 1); await D.probarNuevo(); inicios(D, 30, D.S.genes.nuevo.corte + 1, 101);
    const gana = D.probarNuevo(); poner(D); await gana;
    assert(!D.S.genes.red && D.S.genes.nuevo.estado === "reuniendo datos", "instala con " + nombre);
  }
  console.log("OK  los interruptores mandan también a media vuelta");

  // 2h. Tiempo: entrenar el nuevo puede tardar hasta el triple (reloj de mentira: el de siempre tarda 1)
  for (const [veces, estadoFinal] of [[2.5, "activo"], [3.5, "no mejora"]]) {
    const R = mundo(); inicios(R, 60, 1000, 1); await R.probarNuevo(); inicios(R, 30, R.S.genes.nuevo.corte + 1, 101);
    let n = 0, t = 0; R.estado.reloj = () => { const i = n++; if (i % 2) t += i < 10 ? 1 : veces; return t; };
    await R.probarNuevo(); assert.strictEqual(R.S.genes.nuevo.estado, estadoFinal, `tardando ${veces} veces más`);
  }
  console.log("OK  tope de tiempo 3x");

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
  await M.probarNuevo(); assert(M.S.genes.nuevo.corte, "otro intento con un corte nuevo"); assert.strictEqual(M.S.genes.nuevo.estado, "reuniendo datos");
  console.log("OK  si no gana, sigue el actual");

  // 8b. El olvido se ve en Inicios anteriores al corte que no entran en el entrenamiento (uno de cada cinco)
  const alReves = f => !gusta(f), antiguo = mundo(); inicios(antiguo, 60, 1000, 1);
  M = mundo(); M.S.genes = {red: M.redCrece(antiguo.feedPairs(), [], M.genes(), null)};
  for (let i = 0; i < 20; i++) inicios(M, 1, 1000 + i, 2000 + i, i % 5 ? alReves : gusta); // 20 Inicios: caben enteros en las 3000 parejas
  assert.strictEqual(new Set(M.feedPairs().map(p => p[3])).size, 20);
  await M.probarNuevo(); assert.strictEqual(M.S.genes.nuevo.olvida, true, "no ve que ha olvidado lo antiguo");
  console.log("OK  detecta el olvido");

  // 9. Con «Mejora automática» apagada solo lo propone
  M = mundo(); M.S.genes = {manual: true}; inicios(M, 60, 1000, 1); await M.probarNuevo(); inicios(M, 30, M.S.genes.nuevo.corte + 1, 101); await M.probarNuevo();
  assert(M.S.genes.prop?.nuevo && !M.S.genes.red);
  console.log("OK  con permiso: lo propone y no lo pone");

  // 9b. La propuesta se queda hasta que se acepta, se rechaza o se enciende la mejora automática; mientras, no hay corte nuevo
  const propuesta = JSON.stringify(M.S.genes.prop);
  await M.evolve(); await M.probarNuevo(); M.algoSet(M.genes(), "otra versión", true);
  assert.strictEqual(JSON.stringify(M.S.genes.prop), propuesta, "la propuesta se ha perdido");
  assert(!M.S.genes.nuevo.corte, "corte nuevo con una propuesta pendiente");
  const pendiente = JSON.stringify(M.S.genes);
  M.algoAccept(); assert(!M.S.genes.prop && M.S.genes.red && M.S.genes.nuevo.estado === "activo");
  M.S.genes = JSON.parse(pendiente); M.algoReject(); assert(!M.S.genes.prop && !M.S.genes.red);
  M.S.genes = JSON.parse(pendiente); M.algoOpc("manual", false); assert(!M.S.genes.prop);
  console.log("OK  la propuesta espera tu respuesta");

  // 9c. Si el actual cambia después del corte, el nuevo tampoco puede perder contra el de ahora
  const lineal = f => f[0] > .5;
  const hastaMedir = async w => {
    M = mundo(); inicios(M, 60, 1000, 1, lineal); await M.probarNuevo(); inicios(M, 30, M.S.genes.nuevo.corte + 1, 101, lineal);
    M.S.genes = {...M.S.genes, w}; await M.probarNuevo(); return M.S.genes;
  };
  let G = await hastaMedir([3, 0, 0, 0, 0, 0, 0, 0]); // el de ahora acierta el 100 %
  assert(G.nuevo.ultimo.b < 1); assert.strictEqual(G.nuevo.estado, "no mejora", "ha sustituido a uno mejor"); assert.deepStrictEqual(G.w, [3, 0, 0, 0, 0, 0, 0, 0]); assert(!G.red);
  console.log("OK  no sustituye a uno que acierta más");
  const medio = [3, .5, 0, 0, 0, 0, 0, 0];
  G = await hastaMedir(medio);
  const delAhora = M.medirNuevo(M.apartados(1059.5).lista, {w: medio, red: null}, {w: medio, red: null}).a; // los Inicios apartados son los posteriores a los 60 primeros
  assert.strictEqual(G.nuevo.estado, "activo");
  assert(G.hist.at(-1).de.includes(`del ${Math.round(delAhora * 100)} % al`), `el historial no dice el ${Math.round(delAhora * 100)} % del sustituido: ${G.hist.at(-1).de}`);
  console.log("OK  el porcentaje es el del sustituido");

  // 10. El actual sigue funcionando y, con el nuevo activo, la red crece sobre la suya
  M = mundo(); inicios(M, 60, 1000, 9); M.S.genes = {nuevo: {estado: "activo", version: 1}};
  let t0 = Date.now(); await M.evolve(); assert.strictEqual(M.S.genes.nuevo.estado, "activo"); assert(M.S.genes.curva.length);
  console.log(`OK  evolve con el nuevo activo (${Date.now() - t0} ms)`);

  // Tiempos con el tope de datos (150 Inicios), para ver si bloquea la pantalla
  M = mundo(); inicios(M, 150, 1000, 11);
  t0 = Date.now(); M.redCrece(M.feedPairs(), [], M.genes(), null); const tn = Date.now() - t0;
  t0 = Date.now(); await M.evolve(); const tv = Date.now() - t0;
  console.log(`    150 Inicios, ${M.feedPairs().length} parejas: entrenar el nuevo ${tn} ms; vuelta completa del actual ${tv} ms; guardado ${Math.round(JSON.stringify(M.S.shown).length / 1024)} KB`);
})().catch(e => { console.error("FALLA", e.message); process.exit(1); });
