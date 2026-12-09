// Prueba del «algoritmo sano»: demuestra que lo que aprende Brota no premia el tiempo de visionado.
// Uso (con el servidor de desarrollo en el 8091): node prueba.mjs "" "$(cat herramientas/prueba_sano.js)"
// No guarda nada: sustituye save() y restaura el estado al acabar.
(async () => {
  const R = [], ok = (n, c, x = "") => R.push((c ? "OK    " : "FALLA ") + n + (x ? "  [" + x + "]" : "")), esp = ms => new Promise(r => setTimeout(r, ms));
  const save0 = window.save, S0 = JSON.stringify({g: S.genes, h: S.history, l: S.liked, k: S.skips, d: S.hidden, s: S.shown, w: S.wb, b: S.subs, a: S.later, i: S.lists}), wt0 = localStorage.watchtime;
  window.save = () => {};
  const f = (...i) => Array.from({length: 8}, (_, k) => i.includes(k) ? 1 : 0), sano = () => (S.genes = {}), viejo = () => (S.genes = {sinSano: true});
  S.liked = []; S.skips = []; S.hidden = []; S.subs = []; S.later = []; S.lists = []; S.wb = {noche: false};
  // 1. El objetivo de aprender es la satisfacción (verlo casi entero o «me gusta»), no arrancar
  const mk = (id, vis) => ({id, title: "video " + id, channel: "c" + id, vis, t: Date.now()});
  S.history = [mk("a", .95), mk("b", .05), mk("c", .1)];
  S.shown = [{t: Date.now(), v: [["a", f(0)], ["b", f(1)], ["c", f(2)], ["z", f(3)]]}];
  sano(); let PR = feedPairs();
  ok("1 sano: solo el vídeo visto casi entero es «lo elegido»", PR.length > 0 && PR.every(p => p[0][0] === 1), PR.length + " parejas");
  viejo(); PR = feedPairs();
  ok("1 control, apagado: arrancar también contaba", PR.some(p => p[0][1] === 1) && PR.some(p => p[0][2] === 1));
  // 2. «Visto» necesita 3 s de verdad
  sano(); S.history = [];
  addHistory({id: "t1", title: "uno", channel: "x"}); ok("2 al abrirlo no cuenta todavía", S.history.length === 0);
  cancelHist(); await esp(3300); ok("2 si te vas antes de 3 s, no cuenta nunca", S.history.length === 0);
  addHistory({id: "t2", title: "dos", channel: "x"}); await esp(3300); ok("2 pasados 3 s, cuenta", S.history.length === 1);
  // 3. Atracón: empuje máximo en 60, cero en 70 y negativo por encima
  sano(); ok("3 máximo en RSI 60", impulso(60) === 1 && impulso(60) > impulso(55) && impulso(60) > impulso(65));
  ok("3 cero en 70 y negativo por encima", impulso(70) === 0 && impulso(80) < 0 && impulso(95) < impulso(80));
  viejo(); ok("3 control, apagado: como antes (máximo en 70)", impulso(70) === 1 && impulso(75) > 0);
  // 4. Pesa lo que ves, no lo que arrancas; «no me interesa» resta también al canal
  const h = vis => Array.from({length: 6}, (_, i) => ({id: "p" + i, title: "pelicula espacial " + i, channel: "canalX", vis, t: Date.now()}));
  sano(); S.history = h(.1); const lo = profile().ch.canalX; S.history = h(1); const hi = profile().ch.canalX;
  ok("4 ver el 10 % pesa 5 veces menos que verlo entero", lo < hi * .2, lo.toFixed(2) + " frente a " + hi.toFixed(2));
  S.history = []; S.hidden = [{id: "q", title: "otra cosa", channel: "canalY"}];
  ok("4 «no me interesa» resta al canal", profile().ch.canalY < 0); viejo(); ok("4 control, apagado: solo restaba palabras", !(profile().ch.canalY < 0)); S.hidden = [];
  // 5. Variedad: sitio para lo que eliges y tope por tema en atracón
  const K = {explore: .3, fresh: .4}, mkc = (i, hot, propio) => ({id: "v" + i, title: "t" + i, channel: "ch" + i, tw: new Set(["w" + i]), score: hot ? 10 - i * .01 : 1, hotk: hot ? ["tema"] : [], propio, discover: false});
  const cs = () => [...Array(20).keys()].map(i => mkc(i, true, false)).concat([...Array(10).keys()].map(i => mkc(20 + i, false, i % 3 === 0)));
  sano(); let o = pickFeed(cs(), K);
  ok("5 antiburbuja: como mucho 3 de los 12 primeros del mismo tema", o.slice(0, 12).filter(v => v.hotk.length).length <= 3, o.slice(0, 12).filter(v => v.hotk.length) + "");
  ok("5 de cada 3 huecos, uno es de lo que eliges tú", [0, 3, 6, 9].every(k => o.slice(k, k + 3).some(v => v.propio)));
  viejo(); o = pickFeed(cs(), K); ok("5 control, apagado: sí se llenaba de un tema", o.slice(0, 12).filter(v => v.hotk.length).length > 3);
  // 6. Pausa a los 45 min de reproducción continua
  sano(); WATCHING = null; CONT = 45 * 60; AUTON = 0; window.NEXT = null; autoNext();
  ok("6 a los 45 min seguidos, Brota pregunta", !!$("pausa") && /45/.test($("pausa").textContent)); $("pausa")?.remove(); CONT = 0;
  // 6b. «Seguidos» de verdad: dos bloques de 30 min separados 1 h no suman; uno de 45 min sí
  sano(); const P0 = P; P = {time: () => 0, pause() {}}; CONT = 0; CONT_T = 0; lastT = null;
  P.time = () => 0; addWatchTime(); for (let t = 5; t <= 1800; t += 5) { P.time = () => t; addWatchTime(); }
  CONT_T = Date.now() - 3600e3; P.time = () => 0; lastT = null; addWatchTime(); for (let t = 5; t <= 1800; t += 5) { P.time = () => t; addWatchTime(); }
  ok("6 dos bloques de 30 min separados 1 h no disparan la pausa", CONT <= 1800 + 5 && !larga(), Math.round(CONT) + " s");
  CONT = 0; P.time = () => 0; lastT = null; addWatchTime(); for (let t = 5; t <= 2710; t += 5) { P.time = () => t; addWatchTime(); }
  ok("6 un bloque seguido de 45 min sí", larga(), Math.round(CONT) + " s"); P = P0; CONT = 0; lastT = null;
  // 7. Modo noche
  S.wb = {}; ok("7 noche de 23:00 a 7:00, encendido de fábrica", noche(23) && noche(2) && !noche(7) && !noche(12)); S.wb = {noche: false}; ok("7 se puede apagar", !noche(23));
  // 8-9. Automejora con freno: los pesos de visitas e impulso no suben más de 0,5 sobre los de fábrica
  const par = Array.from({length: 60}, () => [[0, 0, 0, 2, 0, 0, 0, 2], f(0, 1, 2, 4, 5), 1, 0]), base = [1.5, .6, .5, 2.5, .5, 1.2, 1, 2.5];
  sano(); let w = ga(par, META0, base);
  ok("9 el genético no sube visitas ni impulso más de 0,5 sobre fábrica", w[3] <= GENES0[3] + .5 + 1e-9 && w[7] <= GENES0[7] + .5 + 1e-9, w[3] + " y " + w[7]);
  viejo(); let sube = false; for (let i = 0; i < 5 && !sube; i++) { w = ga(par, META0, base); sube = w[3] > GENES0[3] + .5 + 1e-9 || w[7] > GENES0[7] + .5 + 1e-9; } ok("9 control, apagado: antes sí podían subir", sube, w[3] + " y " + w[7]);
  sano(); w = ga(par.map(p => [[2, 0, 0, 0, 0, 0, 0, 0], p[1], 1, 0]), META0, [2.5, .6, .5, .3, .5, 1.2, 1, .8]);
  ok("9 el peso del canal no pasa de 2,0", w[0] <= GENES0[0] + .5 + 1e-9, w[0] + "");
  const dia = n => new Date(Date.now() - n * 864e5).toISOString().slice(0, 10), wt = (a, b) => { const o = {}; for (let i = 0; i < 7; i++) { o[dia(i)] = a * 60; o[dia(i + 7)] = b * 60; } localStorage.watchtime = JSON.stringify(o); };
  sano(); wt(60, 30); ok("9 si esta semana pasas más del 10 % más tiempo, la automejora se frena", frenoTiempo());
  wt(31, 30); ok("9 con un cambio pequeño de tiempo no se frena", !frenoTiempo()); wt(60, 30); viejo(); ok("9 control, apagado: no frena", !frenoTiempo());
  // 10. Tu semana
  sano(); S.history = [{...mk("a", .9)}, {...mk("b", .1)}]; wt(10, 10); go("#/bienestar"); await esp(1200);
  const tx = document.body.innerText; ok("10 «Tu semana» sale en Bienestar", /Tu semana|Your week/.test(tx)); ok("10 sin rachas ni comparaciones", !/racha de|streak of/i.test(tx.replace(/Rachas en los chats|Chat streaks/g, "")));
  // Los 6 idiomas
  for (const L of Object.keys(I18N)) ok("i18n " + L + ": «Modo noche», «Tu semana» y «Algoritmo sano»", ["Modo noche", "Tu semana", "Algoritmo sano", "Cambios de tu algoritmo: {}"].every(k => I18N[L][k]));
  const J = JSON.parse(S0); S.genes = J.g; S.history = J.h; S.liked = J.l; S.skips = J.k; S.hidden = J.d; S.shown = J.s; S.wb = J.w; S.subs = J.b; S.later = J.a; S.lists = J.i;
  if (wt0 == null) localStorage.removeItem("watchtime"); else localStorage.watchtime = wt0; window.save = save0;
  return R.join("\n") + "\n" + (R.some(x => x.startsWith("FALLA")) ? "HAY FALLOS" : "TODO OK (" + R.length + ")");
})()
