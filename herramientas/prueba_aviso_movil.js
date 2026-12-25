// El aviso flotante (index.html) puede usar el ancho de la pantalla: con left:50% y sin width se quedaba en la mitad,
// y en el móvil salía estrujado en cinco líneas.  Uso: node herramientas/prueba_aviso_movil.js
const fs = require("fs"), path = require("path"), assert = require("assert");
const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8");
const regla = html.match(/\.toast\{[^}]*\}/)?.[0] || "";
try {
  assert(/[;{]width:max-content[;}]/.test(regla), "el aviso no crece según su texto");
  assert(/[;{]max-width:[^;}]*100vw - 32px/.test(regla), "el aviso no tiene tope en la pantalla");
  console.log("BIEN el aviso usa el ancho de la pantalla");
} catch (e) { console.log("FALLO", e.message); process.exit(1); }
