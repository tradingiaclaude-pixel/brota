//! «Seguir viendo» (T33, R2): por donde vas en cada video. Vive en su propio archivo, `progreso.json`, dentro de la
//! carpeta de datos; no toca `datos.json` ni ningun otro. Mismo formato y mismas reglas que la web (`index.html`,
//! `trackProgress`): `{"<id>": {"t": segundos, "d": duracion, "at": marca de tiempo en ms}}`.
//!
//! - Solo se guarda id, segundos, duracion y fecha: nada personal.
//! - No se guarda si llevas menos de 5 s o si quedan menos de 30 s; un video terminado se borra.
//! - Maximo 50 videos: sale el mas antiguo.
//! - Si el archivo falta o esta roto, se trata como vacio y la app arranca igual. Borrarlo solo pierde las posiciones.
use crate::datos::Datos;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const ARCHIVO: &str = "progreso.json";
/// Cuantos videos se recuerdan.
pub const MAXIMO: usize = 50;
/// Por debajo de estos segundos vistos no se guarda.
pub const MIN_VISTO: f64 = 5.0;
/// Si quedan menos de estos segundos para el final, se da por visto.
pub const MIN_RESTANTE: f64 = 30.0;

/// Una posicion guardada.
#[derive(Clone, Debug, PartialEq)]
pub struct Posicion {
    pub t: u64,
    pub d: u64,
    pub at: u64,
}

/// Un video de «Seguir viendo».
#[derive(Clone, Debug, PartialEq)]
pub struct Fila {
    pub id: String,
    /// Vacio si no se conoce todavia (la pantalla pone un texto neutro).
    pub titulo: String,
    pub canal: String,
    pub t: u64,
    pub d: u64,
}

/// Todas las posiciones, por id de video.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progreso {
    mapa: BTreeMap<String, Posicion>,
}

impl Progreso {
    /// Lee `progreso.json`. Falta, roto o con otra forma: vacio (no se crea ningun otro archivo).
    pub fn leer(d: &Datos) -> Progreso {
        let Ok(bytes) = std::fs::read(d.ruta(ARCHIVO)) else { return Progreso::default() };
        match serde_json::from_slice::<Value>(&bytes) {
            Ok(v) => Progreso::desde_json(&v),
            Err(_) => Progreso::default(),
        }
    }

    fn desde_json(v: &Value) -> Progreso {
        let mut mapa = BTreeMap::new();
        if let Some(o) = v.as_object() {
            for (id, p) in o {
                let n = |k: &str| p.get(k).and_then(|x| x.as_f64()).filter(|x| x.is_finite() && *x >= 0.0).map(|x| x as u64);
                if let (Some(t), Some(d), Some(at)) = (n("t"), n("d"), n("at")) {
                    if d > 0 && t <= d {
                        mapa.insert(id.clone(), Posicion { t, d, at });
                    }
                }
            }
        }
        let mut p = Progreso { mapa };
        p.recortar();
        p
    }

    fn a_json(&self) -> Value {
        let mut o = serde_json::Map::new();
        for (id, p) in &self.mapa {
            o.insert(id.clone(), json!({"t": p.t, "d": p.d, "at": p.at}));
        }
        Value::Object(o)
    }

    /// Escribe solo `progreso.json` (a un `.tmp` y lo cambia de sitio, asi no queda a medias).
    pub fn guardar(&self, d: &Datos) -> std::io::Result<()> {
        d.guardar(ARCHIVO, &self.a_json())
    }

    fn recortar(&mut self) {
        if self.mapa.len() <= MAXIMO {
            return;
        }
        let mut v: Vec<(String, u64)> = self.mapa.iter().map(|(k, p)| (k.clone(), p.at)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        for (id, _) in v.into_iter().skip(MAXIMO) {
            self.mapa.remove(&id);
        }
    }

    /// Anota por donde vas (`t` y `duracion` en segundos, `ahora` en ms). Devuelve si algo cambio.
    pub fn anotar(&mut self, id: &str, t: f64, duracion: f64, ahora: u64) -> bool {
        if id.is_empty() || !t.is_finite() || !duracion.is_finite() || duracion <= 0.0 || t < MIN_VISTO {
            return false;
        }
        if t > duracion - MIN_RESTANTE {
            return self.mapa.remove(id).is_some(); // ya lo has terminado
        }
        self.mapa.insert(id.to_string(), Posicion { t: t.floor() as u64, d: duracion.floor() as u64, at: ahora });
        self.recortar();
        true
    }

    /// El video se ha visto entero: se borra.
    pub fn terminado(&mut self, id: &str) -> bool {
        self.mapa.remove(id).is_some()
    }

    /// Desde que segundo seguir este video, si hay algo guardado.
    pub fn desde(&self, id: &str) -> Option<f64> {
        self.mapa.get(id).map(|p| p.t as f64)
    }

    /// Los ids, del visto mas recientemente al mas antiguo.
    pub fn recientes(&self) -> Vec<String> {
        let mut v: Vec<(&String, u64)> = self.mapa.iter().map(|(k, p)| (k, p.at)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        v.into_iter().map(|(k, _)| k.clone()).collect()
    }

    /// La fila «Seguir viendo»: hasta `max` videos con su posicion, del mas reciente al mas antiguo.
    /// El titulo y el canal NO estan en `progreso.json` (su formato no cambia): se buscan, solo para leer,
    /// en las listas que Brota ya tiene (`fuentes`: historial, me gusta, ver mas tarde...). Sin titulo conocido sale vacio.
    pub fn seguir_viendo(&self, fuentes: &[&[Value]], max: usize) -> Vec<Fila> {
        let texto = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty()).map(str::to_string);
        self.recientes()
            .into_iter()
            .take(max)
            .filter_map(|id| {
                let p = self.mapa.get(&id)?;
                let conocido = fuentes.iter().flat_map(|l| l.iter()).find(|v| v.get("id").and_then(|x| x.as_str()) == Some(id.as_str()) && texto(v, "title").is_some());
                Some(Fila {
                    titulo: conocido.and_then(|v| texto(v, "title")).unwrap_or_default(),
                    canal: conocido.and_then(|v| texto(v, "channel")).unwrap_or_default(),
                    t: p.t,
                    d: p.d,
                    id,
                })
            })
            .collect()
    }

    pub fn len(&self) -> usize {
        self.mapa.len()
    }

    pub fn is_empty(&self) -> bool {
        self.mapa.is_empty()
    }
}

/// Ahora, en milisegundos desde 1970 (como `Date.now()` de la web).
pub fn ahora_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn datos() -> (tempfile::TempDir, Datos) {
        let t = tempfile::tempdir().unwrap();
        let d = Datos::en(t.path()).unwrap();
        (t, d)
    }

    #[test]
    fn sin_archivo_esta_vacio_y_no_falla() {
        let (_t, d) = datos();
        let p = Progreso::leer(&d);
        assert!(p.is_empty());
        assert_eq!(p.desde("x"), None);
    }

    #[test]
    fn un_archivo_roto_se_trata_como_vacio_y_no_crea_otros_archivos() {
        let (t, d) = datos();
        std::fs::write(d.ruta(ARCHIVO), b"{ esto no es json").unwrap();
        assert!(Progreso::leer(&d).is_empty());
        std::fs::write(d.ruta(ARCHIVO), b"[1,2,3]").unwrap();
        assert!(Progreso::leer(&d).is_empty());
        let nombres: Vec<_> = std::fs::read_dir(t.path()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
        assert_eq!(nombres, vec![ARCHIVO.to_string()]);
    }

    #[test]
    fn guarda_y_recupera_con_el_formato_de_la_web() {
        let (_t, d) = datos();
        let mut p = Progreso::default();
        assert!(p.anotar("abc", 84.7, 600.0, 1000));
        p.guardar(&d).unwrap();
        let v: Value = serde_json::from_slice(&std::fs::read(d.ruta(ARCHIVO)).unwrap()).unwrap();
        assert_eq!(v, json!({"abc": {"t": 84, "d": 600, "at": 1000}}));
        assert_eq!(Progreso::leer(&d).desde("abc"), Some(84.0));
    }

    #[test]
    fn seguir_viendo_pone_el_titulo_que_ya_se_conoce_sin_tocar_el_archivo() {
        let (_t, d) = datos();
        let mut p = Progreso::default();
        p.anotar("a", 30.0, 600.0, 1000);
        p.anotar("b", 60.0, 300.0, 3000);
        p.anotar("c", 90.0, 900.0, 2000);
        p.guardar(&d).unwrap();
        let antes = std::fs::read(d.ruta(ARCHIVO)).unwrap();
        let historial = vec![json!({"id": "a", "title": "Video A", "channel": "Canal 1"}), json!({"id": "x", "title": "Otro"})];
        let later = vec![json!({"id": "c", "title": "  "}), json!({"id": "c", "title": "Video C", "channel": ""})];
        let f = p.seguir_viendo(&[&historial, &later], 10);
        let ids: Vec<_> = f.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["b", "c", "a"], "del mas reciente al mas antiguo");
        assert_eq!((f[0].titulo.as_str(), f[0].t, f[0].d), ("", 60, 300), "b no se conoce: titulo vacio");
        assert_eq!(f[1].titulo, "Video C", "se salta el titulo en blanco y usa el siguiente");
        assert_eq!((f[2].titulo.as_str(), f[2].canal.as_str()), ("Video A", "Canal 1"));
        assert_eq!(p.seguir_viendo(&[&historial], 2).len(), 2, "respeta el maximo");
        assert_eq!(std::fs::read(d.ruta(ARCHIVO)).unwrap(), antes, "solo lee");
    }

    #[test]
    fn menos_de_5_segundos_no_se_guarda() {
        let mut p = Progreso::default();
        assert!(!p.anotar("a", 4.9, 600.0, 1));
        assert!(!p.anotar("a", 0.0, 600.0, 1));
        assert!(p.is_empty());
        assert!(p.anotar("a", 5.0, 600.0, 1));
    }

    #[test]
    fn a_menos_de_30_segundos_del_final_no_se_guarda_y_borra_lo_anterior() {
        let mut p = Progreso::default();
        assert!(p.anotar("a", 100.0, 600.0, 1));
        assert!(!p.anotar("b", 571.0, 600.0, 2)); // quedan 29 s: no se guarda
        assert_eq!(p.desde("b"), None);
        assert!(p.anotar("a", 571.0, 600.0, 3)); // terminado: se borra lo que habia
        assert_eq!(p.desde("a"), None);
        assert!(p.anotar("c", 570.0, 600.0, 4)); // quedan justo 30 s: aun se guarda
    }

    #[test]
    fn datos_raros_no_se_guardan() {
        let mut p = Progreso::default();
        assert!(!p.anotar("", 50.0, 600.0, 1));
        assert!(!p.anotar("a", f64::NAN, 600.0, 1));
        assert!(!p.anotar("a", 50.0, 0.0, 1));
        assert!(!p.anotar("a", 50.0, f64::INFINITY, 1));
        assert!(p.is_empty());
    }

    #[test]
    fn con_mas_de_50_se_quedan_los_50_mas_recientes() {
        let mut p = Progreso::default();
        for i in 0..60u64 {
            p.anotar(&format!("v{i}"), 100.0, 600.0, 1000 + i);
        }
        assert_eq!(p.len(), MAXIMO);
        assert_eq!(p.desde("v9"), None);
        assert!(p.desde("v10").is_some());
        assert!(p.desde("v59").is_some());
        assert_eq!(p.recientes()[0], "v59");
        // tambien al leer un archivo ya largo
        let mut o = serde_json::Map::new();
        for i in 0..70u64 {
            o.insert(format!("w{i}"), json!({"t": 50, "d": 600, "at": i}));
        }
        let q = Progreso::desde_json(&Value::Object(o));
        assert_eq!(q.len(), MAXIMO);
        assert!(q.desde("w19").is_none() && q.desde("w20").is_some());
    }

    #[test]
    fn borrar_el_archivo_no_rompe_nada() {
        let (_t, d) = datos();
        let mut p = Progreso::default();
        p.anotar("a", 100.0, 600.0, 1);
        p.guardar(&d).unwrap();
        std::fs::remove_file(d.ruta(ARCHIVO)).unwrap();
        assert!(Progreso::leer(&d).is_empty());
    }

    #[test]
    fn guardar_solo_escribe_progreso_json() {
        let (t, d) = datos();
        std::fs::write(d.ruta("datos.json"), b"{\"history\":[]}").unwrap();
        let antes = std::fs::read(d.ruta("datos.json")).unwrap();
        let mut p = Progreso::default();
        p.anotar("a", 100.0, 600.0, 1);
        p.guardar(&d).unwrap();
        assert_eq!(std::fs::read(d.ruta("datos.json")).unwrap(), antes);
        let mut nombres: Vec<_> = std::fs::read_dir(t.path()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
        nombres.sort();
        assert_eq!(nombres, vec!["datos.json".to_string(), "datos.lock".to_string(), ARCHIVO.to_string()]);
    }

    #[test]
    fn entradas_mal_formadas_se_ignoran_sin_tirar_las_buenas() {
        let v = json!({"ok": {"t": 10, "d": 100, "at": 5}, "mal": {"t": "x"}, "neg": {"t": -1, "d": 100, "at": 1}, "pasado": {"t": 200, "d": 100, "at": 1}});
        let p = Progreso::desde_json(&v);
        assert_eq!(p.len(), 1);
        assert_eq!(p.desde("ok"), Some(10.0));
    }
}
