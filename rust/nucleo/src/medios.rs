//! Foto de perfil y clave de dispositivo (T23, F1 paso 3b): lo mismo que `/api/perfil` con `foto` y con `clave`,
//! y `save_media(.., "img")` de `server.py`, con los mismos archivos (`media/<24 hex>.<ext>` y `usuarios.json`).
//!
//! Diferencias a proposito (mas estrictas que Python, nunca mas laxas):
//! - el ID de clave y las coordenadas se comprueban enteros; Python acepta un salto de linea al final (`$`).
//! - una foto con base64 roto da el aviso «Ese archivo no vale» en vez del error interno de Python.
use crate::cuentas::{cambiar_usuario, quien, token_hex, Error};
use crate::datos::Datos;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use base64::Engine;
use serde_json::{json, Map, Value};
use std::fs;
use std::io::Write;

/// 3 MB como mucho (igual que Python).
pub const MEDIA_MAX: usize = 3 << 20;
const AVISO_FOTO: &str = "Ese archivo no vale: fotos JPG, PNG o WebP y notas de voz, de 3 MB como mucho";
/// Como mucho 8 dispositivos con clave por persona.
pub const DISPOSITIVOS_MAX: usize = 8;

/// El texto base64 de una URL `data:` (lo que va despues de la primera coma), sin protestar por caracteres sobrantes.
pub(crate) fn decodificar(data_url: &str) -> Option<Vec<u8>> {
    let cuerpo = data_url.split_once(',').map_or(data_url, |(_, b)| b);
    let limpio: String = cuerpo.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '+' || *c == '/').collect();
    let motor = GeneralPurpose::new(&alphabet::STANDARD, GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent).with_decode_allow_trailing_bits(true));
    motor.decode(limpio).ok()
}

/// Que foto es de verdad, por sus primeros bytes y no por lo que dice ser.
pub fn tipo_de_foto(raw: &[u8]) -> Option<&'static str> {
    if raw.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("jpg")
    } else if raw.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("png")
    } else if raw.starts_with(b"RIFF") && raw.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else {
        None
    }
}

/// Guarda una foto que llega como URL `data:` en `media/` y devuelve el nombre del archivo.
pub fn guardar_foto(d: &Datos, data_url: &str) -> Result<String, Error> {
    let aviso = || Error::Aviso(AVISO_FOTO.into());
    let raw = decodificar(data_url).ok_or_else(aviso)?;
    let ext = tipo_de_foto(&raw).filter(|_| raw.len() <= MEDIA_MAX).ok_or_else(aviso)?;
    let nombre = format!("{}.{ext}", token_hex(12));
    fs::create_dir_all(d.ruta("media"))?;
    let mut f = fs::File::create(d.ruta("media").join(&nombre))?;
    f.write_all(&raw)?;
    Ok(nombre)
}

/// ¿Es el nombre de un archivo de `media/` que Brota pudo crear? (`^[0-9a-f]{24}\.(jpg|png|webp|webm|ogg|m4a|bin)$`)
pub fn es_nombre_de_media(n: &str) -> bool {
    let Some((base, ext)) = n.split_once('.') else { return false };
    base.len() == 24 && base.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) && ["jpg", "png", "webp", "webm", "ogg", "m4a", "bin"].contains(&ext)
}

/// `/api/perfil` con `foto`: la foto de perfil; vacia la quita. La anterior se borra del disco.
pub fn poner_foto(d: &Datos, token: Option<&str>, foto: &str) -> Result<Value, Error> {
    if quien(d, token)?.is_none() {
        return Err(Error::Aviso("Elige antes tu nombre".into()));
    }
    let nueva = if foto.is_empty() { None } else { Some(guardar_foto(d, foto)?) };
    let pic = nueva.as_ref().map_or(String::new(), |n| format!("/api/media?id={n}"));
    let mut vieja = String::new();
    let r = cambiar_usuario(d, token, |u| {
        vieja = u.get("picture").and_then(|p| p.as_str()).unwrap_or("").to_string();
        u["picture"] = Value::String(pic);
    });
    match r {
        Ok(u) => {
            let id = vieja.rsplit("id=").next().unwrap_or("");
            if es_nombre_de_media(id) {
                let _ = fs::remove_file(d.ruta("media").join(id));
            }
            Ok(u)
        }
        Err(e) => {
            if let Some(n) = nueva {
                let _ = fs::remove_file(d.ruta("media").join(n)); // si el perfil no se guarda, la foto tampoco se queda
            }
            Err(e)
        }
    }
}

fn es_hex16(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Una coordenada de una clave publica P-256 en base64url (43 caracteres).
fn es_coordenada(s: &str) -> bool {
    s.len() == 43 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// `/api/perfil` con `clave`: la clave publica de este dispositivo para el cifrado de extremo a extremo
/// (la privada no sale de el). Hasta 8 dispositivos por persona; se quedan los mas recientes.
pub fn poner_clave(d: &Datos, token: Option<&str>, k: &Value, ahora_ms: i64) -> Result<Value, Error> {
    if quien(d, token)?.is_none() {
        return Err(Error::Aviso("Elige antes tu nombre".into()));
    }
    let texto = |c: &str| k.get(c).and_then(|v| v.as_str()).unwrap_or("");
    let (id, x, y) = (texto("id"), texto("x"), texto("y"));
    if !(es_hex16(id) && es_coordenada(x) && es_coordenada(y)) {
        return Err(Error::Aviso("Esa clave no vale".into()));
    }
    cambiar_usuario(d, token, |u| {
        let mut claves: Vec<(String, Value)> = u.get("claves").and_then(|c| c.as_object()).map(|c| c.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
        let nueva = json!({"x": x, "y": y, "t": ahora_ms});
        match claves.iter_mut().find(|(k, _)| k == id) {
            Some(e) => e.1 = nueva,
            None => claves.push((id.to_string(), nueva)),
        }
        let t = |v: &Value| v.get("t").and_then(|t| t.as_i64()).unwrap_or(0);
        claves.sort_by(|a, b| t(&b.1).cmp(&t(&a.1))); // estable: a igual `t`, el orden que ya tenian (como `sorted` de Python)
        claves.truncate(DISPOSITIVOS_MAX);
        u["claves"] = Value::Object(claves.into_iter().collect::<Map<String, Value>>());
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::cuentas::{guardar_perfil, token_de_cookie, LimiteNuevos};

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n0123456789";

    fn url(b: &[u8]) -> String {
        format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b))
    }

    /// Una carpeta con un perfil ya creado; devuelve su token.
    fn con_perfil() -> (tempfile::TempDir, Datos, String) {
        let t = tempfile::tempdir().unwrap();
        let d = Datos::en(t.path()).unwrap();
        let p = guardar_perfil(&d, None, "Ana", None, false, "198.51.100.1", 1_800_000_000_000, &mut LimiteNuevos::default(), false).unwrap().unwrap();
        let tok = token_de_cookie(&p.cookie.unwrap()).unwrap();
        (t, d, tok)
    }

    fn fotos(d: &Datos) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(d.ruta("media")).map(|r| r.map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        v.sort();
        v
    }

    #[test]
    fn foto_se_guarda_y_la_vieja_se_borra() {
        let (_t, d, tok) = con_perfil();
        let u = poner_foto(&d, Some(&tok), &url(PNG)).unwrap();
        let pic = u["picture"].as_str().unwrap().to_string();
        assert!(pic.starts_with("/api/media?id="));
        let n1 = pic.rsplit("id=").next().unwrap().to_string();
        assert!(es_nombre_de_media(&n1) && n1.ends_with(".png"));
        assert_eq!(fs::read(d.ruta("media").join(&n1)).unwrap(), PNG);
        let u = poner_foto(&d, Some(&tok), &url(b"\xff\xd8\xff\xe0JFIF....")).unwrap();
        let n2 = u["picture"].as_str().unwrap().rsplit("id=").next().unwrap().to_string();
        assert!(n2.ends_with(".jpg") && n1 != n2);
        assert_eq!(fotos(&d), vec![n2.clone()], "la foto anterior no se queda en el disco");
        let u = poner_foto(&d, Some(&tok), "").unwrap();
        assert_eq!(u["picture"], "");
        assert!(fotos(&d).is_empty());
    }

    #[test]
    fn foto_falsa_o_grande_se_rechaza_y_no_deja_archivo() {
        let (_t, d, tok) = con_perfil();
        for malo in [url(b"MZ este es un exe"), url(b"RIFF....AVI LIST"), url(b""), "no es base64 %%%".to_string(), url(&[PNG, &vec![0u8; MEDIA_MAX]].concat())] {
            let e = poner_foto(&d, Some(&tok), &malo).unwrap_err();
            assert_eq!(e.to_string(), AVISO_FOTO);
        }
        assert!(fotos(&d).is_empty());
        assert_eq!(quien(&d, Some(&tok)).unwrap().unwrap()["picture"], "");
        // WebP de verdad: RIFF + 4 bytes + WEBP
        assert!(poner_foto(&d, Some(&tok), &url(b"RIFF\x10\0\0\0WEBPVP8 ")).is_ok());
    }

    #[test]
    fn foto_y_clave_piden_perfil() {
        let t = tempfile::tempdir().unwrap();
        let d = Datos::en(t.path()).unwrap();
        assert_eq!(poner_foto(&d, None, &url(PNG)).unwrap_err().to_string(), "Elige antes tu nombre");
        assert_eq!(poner_foto(&d, Some("falso"), &url(PNG)).unwrap_err().to_string(), "Elige antes tu nombre");
        assert_eq!(poner_clave(&d, None, &json!({}), 1).unwrap_err().to_string(), "Elige antes tu nombre");
        assert!(!d.ruta("media").exists());
    }

    fn clave(id: &str) -> Value {
        json!({"id": id, "x": "A".repeat(43), "y": "b-_".repeat(14) + "x"})
    }

    #[test]
    fn clave_de_dispositivo_valida_y_limita_a_ocho() {
        let (_t, d, tok) = con_perfil();
        for malo in [json!({}), json!({"id": "xyz", "x": "A".repeat(43), "y": "A".repeat(43)}), json!({"id": "0123456789abcdef", "x": "corta", "y": "A".repeat(43)}), json!({"id": "0123456789abcdef\n", "x": "A".repeat(43), "y": "A".repeat(43)}), json!({"id": 5, "x": 1, "y": 2})] {
            assert_eq!(poner_clave(&d, Some(&tok), &malo, 1).unwrap_err().to_string(), "Esa clave no vale");
        }
        for i in 0..10 {
            poner_clave(&d, Some(&tok), &clave(&format!("{i:016x}")), 1000 + i).unwrap();
        }
        let u = quien(&d, Some(&tok)).unwrap().unwrap();
        let ids: Vec<&String> = u["claves"].as_object().unwrap().keys().collect();
        let esperado: Vec<String> = (2..10).rev().map(|i| format!("{i:016x}")).collect();
        assert_eq!(ids, esperado.iter().collect::<Vec<_>>(), "quedan las 8 mas recientes, de la mas nueva a la mas vieja");
        // repetir una clave la renueva (t nuevo) y no crea otra
        let u = poner_clave(&d, Some(&tok), &clave(&format!("{:016x}", 3)), 5000).unwrap();
        assert_eq!(u["claves"].as_object().unwrap().len(), 8);
        assert_eq!(u["claves"].as_object().unwrap().keys().next().unwrap(), &format!("{:016x}", 3));
        assert_eq!(u["claves"][format!("{:016x}", 3)]["t"], 5000);
    }
}
