// Suscripciones (index.html): no se suscribe un canal sin id, y las fotos que llegan a la vez no se pisan.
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
  assert(html.includes("if (d?.avatar) ponAvatar(c.id, d.avatar)") || fallos.length, "la carga de Suscripciones no usa ponAvatar");
  process.exit(fallos.length ? 1 : 0);
})();
