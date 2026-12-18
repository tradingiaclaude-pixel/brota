//! `firma-apk`: SHA-256 (hex, minusculas) del certificado de un APK, leido de su bloque de firma v2/v3.
use sha2::{Digest, Sha256};

fn u32_en(d: &[u8], p: usize) -> Result<usize, String> {
    d.get(p..p + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize).ok_or_else(|| "APK truncado".to_string())
}
fn u64_en(d: &[u8], p: usize) -> Result<usize, String> {
    d.get(p..p + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()) as usize).ok_or_else(|| "APK truncado".to_string())
}

/// Calcula la huella del certificado con que esta firmado el APK `d` (su contenido completo).
pub fn certificado_sha256(d: &[u8]) -> Result<String, String> {
    let eocd = d.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or("no es un APK")?;
    let cd = u32_en(d, eocd + 16)?;
    if cd < 24 || d.get(cd - 16..cd) != Some(b"APK Sig Block 42") {
        return Err("el APK no tiene bloque de firma v2/v3".into());
    }
    let tam = u64_en(d, cd - 24)?;
    let fin = cd - 24;
    let mut pos = cd.checked_sub(tam).ok_or("bloque de firma invalido")?;
    while pos < fin {
        let n = u64_en(d, pos)?;
        let ident = u32_en(d, pos + 8)?;
        if ident == 0x7109_871A || ident == 0xF053_68C0 {
            let mut p = pos + 12;
            p += 4; // firmantes
            p += 4; // firmante
            p += 4; // datos
            let digests = u32_en(d, p)?;
            p += 4 + digests;
            p += 4; // certificados
            let cert = u32_en(d, p)?;
            p += 4;
            let bytes = d.get(p..p + cert).ok_or("APK truncado")?;
            return Ok(Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect());
        }
        pos = pos.checked_add(8 + n).ok_or("bloque de firma invalido")?;
    }
    Err("sin firma v2/v3".into())
}

pub fn imprimir(ruta: &str) -> Result<(), String> {
    let d = std::fs::read(ruta).map_err(|e| format!("{ruta}: {e}"))?;
    println!("{}", certificado_sha256(&d)?);
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// APK minimo: bloque de firma con una entrada v2 (certificado = b"CERT"), directorio central y EOCD.
    fn apk_de_prueba(cert: &[u8]) -> Vec<u8> {
        let mut v2 = Vec::new();
        for campo in [vec![0u8; 4], vec![0u8; 4], vec![0u8; 4]] {
            v2.extend(campo); // firmantes, firmante, datos (solo cuentan 4 bytes cada uno)
        }
        v2.extend(0u32.to_le_bytes()); // digests = 0 bytes
        v2.extend(0u32.to_le_bytes()); // certificados
        v2.extend((cert.len() as u32).to_le_bytes());
        v2.extend(cert);
        let mut par = Vec::new();
        par.extend(((v2.len() + 4) as u64).to_le_bytes());
        par.extend(0x7109_871Au32.to_le_bytes());
        par.extend(&v2);
        let tam = (par.len() + 8 + 16) as u64;
        let mut apk = b"datos del apk".to_vec();
        apk.extend(tam.to_le_bytes());
        apk.extend(&par);
        apk.extend(tam.to_le_bytes());
        apk.extend(b"APK Sig Block 42");
        let cd = apk.len() as u32;
        let mut eocd = b"PK\x05\x06".to_vec();
        eocd.extend([0u8; 12]);
        eocd.extend(cd.to_le_bytes());
        eocd.extend([0u8; 6]);
        apk.extend(eocd);
        apk
    }

    #[test]
    fn la_huella_es_la_del_certificado() {
        let h = certificado_sha256(&apk_de_prueba(b"CERT")).unwrap();
        let esperado: String = Sha256::digest(b"CERT").iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(h, esperado);
    }

    #[test]
    fn un_archivo_que_no_es_apk_da_error_claro() {
        assert_eq!(certificado_sha256(b"hola"), Err("no es un APK".to_string()));
    }
}
