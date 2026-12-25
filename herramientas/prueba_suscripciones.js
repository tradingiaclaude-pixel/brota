// Suscripciones (index.html): no se suscribe un canal sin id, las fotos que llegan a la vez no se pisan y repintar no rehace las tarjetas.
// Uso: node herramientas/prueba_suscripciones.js
const fs = require("fs"), path = require("path"), assert = require("assert");
const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8").replace(/\r/g, "");
const trozo = (desde, hasta) => { const a = html.indexOf(desde), b = html.indexOf(hasta, a); assert(a >= 0 && b > a, "no encuentro " + desde); return html.slice(a, b + hasta.length); };
const fallos = [], prueba = async (nombre, f) => { try { await f(); console.log("BIEN", nombre); } catch (e) { fallos.push(nombre); console.log("FALLO", nombre, e.message); } };

(async () => {
  await prueba("canal sin id", () => {
    const S = {subs: []};
    const subscribe = new Function("S", "save", "sidebar", "currentRoute",
      (html.match(/^const conId = .*$/m)?.[0] || "") + "\n" + trozo("function subscribe(c)", "\n}\n") + "return subscribe;")(S, () => {}, () => {}, () => "");
    for (const id of [undefined, null, "", "null", "undefined"]) subscribe({id, name: null});
    assert.deepStrictEqual(S.subs, [], "se ha suscrito un canal sin id");
    subscribe({id: "@uno", name: "Uno"});
    assert.strictEqual(S.subs.length, 1);
  });

  await prueba("fotos a la vez", async () => {
    const localStorage = {avatars: "{}"}, pintados = [];
    const window = {STORIES: [{id: "a"}, {id: "b"}]};
    const api = async p => { // mientras esta foto llega, la carga por tandas guarda la de otro canal
      const id = p.match(/id=(\w)/)[1];
      localStorage.avatars = JSON.stringify({...JSON.parse(localStorage.avatars), ["otro-" + id]: "x"});
      return {avatar: "foto-" + id};
    };
    const f = new Function("localStorage", "window", "api", "fOn", "document", "CSS", "im", "VIDEOS_POR_CANAL",
      trozo("const avatars =", "const seenStories =").replace(/const seenStories =$/, "") + "return {fillAvatars, ponAvatar: typeof ponAvatar === 'function' ? ponAvatar : null};")(
      localStorage, window, api, () => true, {querySelectorAll: q => (pintados.push(q), [])}, {escape: s => s}, u => u, 8);
    await f.fillAvatars();
    assert.deepStrictEqual(Object.keys(JSON.parse(localStorage.avatars)).sort(), ["a", "b", "otro-a", "otro-b"], "se han perdido fotos");
    assert(f.ponAvatar, "la carga por tandas no tiene cómo pintar la foto al llegar");
    pintados.length = 0; f.ponAvatar("c", "foto-c");
    assert(pintados.some(q => q.startsWith("aside ")), "la barra lateral no se repinta");
  });
  await prueba("repintar no rehace las tarjetas", () => {
    // Un DOM de mentira con lo justo: avisos sueltos y una rejilla de tarjetas
    const nodo = (tag, cls, texto, style = "") => ({
      className: cls, texto, style: {animation: ""}, children: [], padre: null, anima: "running",
      get parentNode() { return this.padre; }, getAnimations() { return [{playState: this.anima}]; },
      classList: {contains: c => cls === c},
      getAttribute: () => null, contains: () => false,
      get outerHTML() { return `<${tag} class="${cls}"${style}>${texto}</${tag}>`; },
      get firstElementChild() { return this.children[0] || null; },
      insertBefore(n, ref) { n.remove(); this.children.splice(ref ? this.children.indexOf(ref) : this.children.length, 0, n); n.padre = this; },
      appendChild(n) { this.insertBefore(n, null); },
      remove() { if (this.padre) this.padre.children.splice(this.padre.children.indexOf(this), 1); this.padre = null; },
      set innerHTML(h) {
        this.children = [];
        for (const [, p, g] of h.matchAll(/<p class="meta">(.*?)<\/p>|<div class="grid">((?:<div class="card"[^>]*>.*?<\/div>)*)<\/div>/g)) {
          if (p !== undefined) { this.appendChild(nodo("p", "meta", p)); continue; }
          const r = nodo("div", "grid", ""); this.appendChild(r);
          for (const [, st, id] of g.matchAll(/<div class="card"( style="[^"]*")?>(.*?)<\/div>/g)) r.appendChild(nodo("div", "card", id, st));
        }
      },
    });
    const el = nodo("div", "r", "");
    const document = {activeElement: null, createElement: () => { const c = nodo("div", "t", ""); return {content: c, set innerHTML(h) { c.innerHTML = h; }}; }};
    const VISTA = {subs: [{id: "a"}, {id: "b"}, {id: "c"}], lists: [], nuevos: new Set(), nota: "", vacio: "", fin: false};
    const pinta = new Function("VISTA", "FILTRO", "document", "$", "grid", "loading", "skel",
      trozo("function pintaCuerpo()", "\nfunction pintaCirculos") + "() {} return pintaCuerpo;")(
      VISTA, {}, document, () => el,
      l => `<div class="grid">${l.map((v, i) => `<div class="card" style="--d:${i}">${v.id}</div>`).join("")}</div>`, t => t, () => "");
    const tarjetas = () => el.children.find(n => n.className === "grid").children;
    VISTA.lists = [[{id: "a1"}], undefined, [{id: "c1"}]]; pinta();
    const [a1, c1] = tarjetas();
    VISTA.lists = [[{id: "a1"}], [{id: "b1"}], [{id: "c1"}]]; VISTA.nota = "aviso"; pinta();
    assert.deepStrictEqual(tarjetas().map(n => n.texto), ["a1", "b1", "c1"]);
    assert(tarjetas()[0] === a1 && tarjetas()[2] === c1, "ha rehecho tarjetas que ya estaban");
    assert.strictEqual(c1.style.animation, "", "se ha cortado la animación de entrada de una tarjeta que no se mueve");
    assert.deepStrictEqual(el.children.map(n => n.className), ["meta", "grid"]);
    VISTA.lists = [undefined, [{id: "b1"}], [{id: "c1"}]]; VISTA.nota = ""; pinta();
    assert.deepStrictEqual(tarjetas().map(n => n.texto), ["b1", "c1"]);
    assert.deepStrictEqual(el.children.map(n => n.className), ["grid"]);
    c1.anima = "finished"; VISTA.lists = [[{id: "c1"}], [{id: "a1"}], [{id: "b1"}]]; pinta(); // c1 pasa delante: moverla la volvería a animar
    assert(tarjetas()[0] === c1, "ha rehecho la tarjeta que cambia de puesto");
    assert.strictEqual(c1.style.animation, "none", "una tarjeta ya animada que se mueve se volvería a animar");
  });
  await prueba("con cientos de canales no se repinta cada ocho", async () => {
    const carga = new Function("vista", "VISTA", "subs", "location", "pintaCuerpo", "api", "ponAvatar", "aqui",
      trozo("async function enTandas", "\n}\n") + trozo("const fallo =", "\n") + "const CANAL_A_LA_VEZ = 8, VIDEOS_POR_CANAL = 8;"
      + "return (async () => {" + trozo("let llegados = 0;", "const mal = lists") + "; return lists; })();");
    for (const [n, maximo] of [[20, 5], [200, 20], [1000, 20]]) {
      const vista = {lists: []}, pintadas = [];
      const lists = await carga(vista, vista, [...Array(n).keys()].map(i => ({id: "c" + i})), {hash: "#/subs"},
        () => pintadas.push(vista.lists.filter(Boolean).length), async () => ({videos: [{id: "v"}]}), () => {}, "#/subs");
      assert.strictEqual(lists.filter(l => l.length).length, n, "faltan canales");
      assert(pintadas[0] >= 1 && pintadas[0] <= 8, "lo primero que llega tiene que verse enseguida: " + pintadas[0]);
      assert(pintadas.length <= maximo, `${n} canales: ${pintadas.length} repintados durante la carga`);
    }
  });
  assert(html.includes("if (d?.avatar) ponAvatar(c.id, d.avatar)") || fallos.length, "la carga de Suscripciones no usa ponAvatar");
  process.exit(fallos.length ? 1 : 0);
})();
