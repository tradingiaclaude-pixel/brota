//! `cargo xtask <orden>`: las herramientas de desarrollo y de la CI de Brota, en Rust (antes eran scripts de Python).
//!
//! Ordenes:
//! - `datos-prueba <carpeta>`: crea datos SINTETICOS (nada de nadie) como los guardaria la 3.8.
//! - `comparar-json <A> <B> [--bytes]`: mismas carpetas JSON (y, con `--bytes`, mismos bytes).
//! - `comprobar-escrituras <antes> <despues>`: lo que escribio la app con `BROTA_AUTOPRUEBA`.
//! - `ppm-a-png <carpeta>`: convierte las capturas `.ppm` (P6) en `.png` y borra el `.ppm`.
//! - `firma-apk <apk>`: SHA-256 del certificado con el que esta firmado un APK.
//! - `idiomas-app`, `idiomas-web` y `version` `[repositorio]`: que no falte ningun texto y que la version sea una sola.
#![forbid(unsafe_code)]

mod apk;
mod datos;
mod png;
mod textos;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["datos-prueba", dir] => datos::crear(dir),
        ["comparar-json", a, b] => datos::comparar(a, b, false),
        ["comparar-json", a, b, "--bytes"] => datos::comparar(a, b, true),
        ["comprobar-escrituras", antes, despues] => datos::comprobar_escrituras(antes, despues),
        ["ppm-a-png", dir] => png::carpeta(dir),
        ["firma-apk", apk] => apk::imprimir(apk),
        ["idiomas-app", raiz @ ..] if raiz.len() < 2 => textos::comprobar(textos::idiomas_app, raiz.first().copied()),
        ["idiomas-web", raiz @ ..] if raiz.len() < 2 => textos::comprobar(textos::idiomas_web, raiz.first().copied()),
        ["version", raiz @ ..] if raiz.len() < 2 => textos::comprobar(textos::version, raiz.first().copied()),
        _ => Err(format!("uso: cargo xtask <orden> ...\n{}", include_str!("uso.txt"))),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
