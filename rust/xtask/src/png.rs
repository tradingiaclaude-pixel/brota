//! `ppm-a-png`: convierte capturas P6 (`.ppm`) a PNG sin librerias de imagen.
use flate2::{write::ZlibEncoder, Compression};
use std::io::Write;

fn crc32(datos: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in datos {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn trozo(sal: &mut Vec<u8>, tipo: &[u8; 4], datos: &[u8]) {
    sal.extend((datos.len() as u32).to_be_bytes());
    let mut t = tipo.to_vec();
    t.extend(datos);
    sal.extend(&t);
    sal.extend(crc32(&t).to_be_bytes());
}

/// PNG RGB de 8 bits a partir de los pixeles `rgb` (ancho*alto*3 bytes).
pub fn a_png(ancho: u32, alto: u32, rgb: &[u8]) -> Result<Vec<u8>, String> {
    let fila = ancho as usize * 3;
    if rgb.len() != fila * alto as usize {
        return Err("el tamaño de los pixeles no cuadra con ancho x alto".into());
    }
    let mut crudo = Vec::with_capacity((fila + 1) * alto as usize);
    for f in rgb.chunks(fila) {
        crudo.push(0);
        crudo.extend(f);
    }
    let mut z = ZlibEncoder::new(Vec::new(), Compression::best());
    z.write_all(&crudo).map_err(|e| e.to_string())?;
    let comprimido = z.finish().map_err(|e| e.to_string())?;
    let mut sal = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend(ancho.to_be_bytes());
    ihdr.extend(alto.to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]);
    trozo(&mut sal, b"IHDR", &ihdr);
    trozo(&mut sal, b"IDAT", &comprimido);
    trozo(&mut sal, b"IEND", &[]);
    Ok(sal)
}

/// Lee un P6 («P6\nancho alto\n255\n» y los pixeles).
pub fn leer_ppm(d: &[u8]) -> Result<(u32, u32, &[u8]), String> {
    let mut partes = d.splitn(4, |&b| b == b'\n');
    let (magia, dims, _max, resto) = (partes.next(), partes.next(), partes.next(), partes.next());
    if magia != Some(b"P6") {
        return Err("no es un PPM P6".into());
    }
    let dims = std::str::from_utf8(dims.ok_or("PPM truncado")?).map_err(|_| "cabecera no valida")?;
    let mut n = dims.split_whitespace().map(|x| x.parse::<u32>());
    match (n.next(), n.next()) {
        (Some(Ok(a)), Some(Ok(h))) => Ok((a, h, resto.ok_or("PPM truncado")?)),
        _ => Err("cabecera no valida".into()),
    }
}

pub fn carpeta(dir: &str) -> Result<(), String> {
    let mut archivos: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("{dir}: {e}"))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "ppm"))
        .collect();
    archivos.sort();
    for p in archivos {
        let d = std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        let (a, h, px) = leer_ppm(&d).map_err(|e| format!("{}: {e}", p.display()))?;
        let png = a_png(a, h, px).map_err(|e| format!("{}: {e}", p.display()))?;
        let sal = p.with_extension("png");
        std::fs::write(&sal, png).map_err(|e| e.to_string())?;
        std::fs::remove_file(&p).map_err(|e| e.to_string())?;
        println!("ok {} {a} {h}", sal.display());
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn crc_de_iend_es_el_conocido() {
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
    }

    #[test]
    fn un_pixel_rojo_da_un_png_valido() {
        let p = a_png(1, 1, &[255, 0, 0]).unwrap();
        assert_eq!(&p[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&p[p.len() - 12..], b"\0\0\0\0IEND\xAE\x42\x60\x82");
    }

    #[test]
    fn lee_la_cabecera_ppm() {
        let (a, h, px) = leer_ppm(b"P6\n2 1\n255\n\x01\x02\x03\x04\x05\x06").unwrap();
        assert_eq!((a, h, px.len()), (2, 1, 6));
        assert!(leer_ppm(b"P5\n1 1\n255\nx").is_err());
    }

    #[test]
    fn tamano_que_no_cuadra_es_error() {
        assert!(a_png(2, 2, &[0; 5]).is_err());
    }
}
