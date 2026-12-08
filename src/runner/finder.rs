// =========================================================================
// CÓDIGO SOLO PARA NATIVO (Windows, Linux, Android)
// =========================================================================
#[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
use std::path::Path;
use std::path::PathBuf;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Mutex, PoisonError};

#[cfg(not(target_arch = "wasm32"))]
use super::instalador;

#[derive(Clone)]
pub struct BinaryPaths {
    pub ytdlp: PathBuf,
    pub ffmpeg: Option<PathBuf>,
}

#[cfg(not(target_arch = "wasm32"))]
pub fn resolver_binarios() -> Result<BinaryPaths, String> {
    let (paths, aviso) = preparar_binarios()?;
    if let Some(aviso) = aviso {
        log::warn!("{aviso}");
    }
    Ok(paths)
}

#[cfg(not(target_arch = "wasm32"))]
struct Preparadas {
    paths: BinaryPaths,
    version: String,
    #[cfg(target_os = "android")]
    android: crate::android_yt_dlp::AndroidTools,
}

/// Reutiliza el runtime validado durante el proceso y consulta la release antes de cada uso.
#[cfg(not(target_arch = "wasm32"))]
pub fn preparar_binarios() -> Result<(BinaryPaths, Option<String>), String> {
    static PREPARADAS: Mutex<Option<Preparadas>> = Mutex::new(None);
    let mut guard = PREPARADAS.lock().unwrap_or_else(PoisonError::into_inner);
    let mut aviso = None;
    if guard.is_none() {
        #[cfg(target_os = "android")]
        let preparadas = {
            let mut android = crate::android_yt_dlp::prepare_android_tools()?;
            aviso = android.aviso.take();
            Preparadas {
                paths: BinaryPaths {
                    ytdlp: android.ytdlp.clone(),
                    ffmpeg: android.ffmpeg.clone(),
                },
                version: android.version.clone(),
                android,
            }
        };
        #[cfg(not(target_os = "android"))]
        let preparadas = {
            let (paths, version) = resolver_desktop()?;
            Preparadas { paths, version }
        };
        *guard = Some(preparadas);
    }
    let preparadas = guard.as_mut().expect("herramientas preparadas");
    // La preparación costosa se reutiliza, pero la release se consulta en cada
    // uso. Una actualización solo cambia la versión activa después de verificar
    // e instalar la nueva; si falla, la versión anterior permanece disponible.
    let update = actualizar_si_necesario(
        &mut preparadas.version,
        instalador::ultima_version_ytdlp().map_err(|e| e.to_string()),
        |ultima| {
            #[cfg(target_os = "android")]
            crate::android_yt_dlp::actualizar_android(&mut preparadas.android, ultima)?;
            #[cfg(not(target_os = "android"))]
            {
                let dir = dir_binarios_gestionados_desktop();
                let solicitud = instalador::solicitud_ytdlp(&dir).map_err(|e| e.to_string())?;
                preparadas.paths.ytdlp =
                    instalador::instalar_version(&solicitud, ultima).map_err(|e| e.to_string())?;
            }
            Ok(())
        },
    );
    if let Err(error) = update {
        let mensaje = format!(
            "No se pudo actualizar yt-dlp: {error}. Se usará la versión {}.",
            preparadas.version
        );
        aviso = Some(match aviso {
            Some(anterior) => format!("{anterior} {mensaje}"),
            None => mensaje,
        });
    }
    Ok((preparadas.paths.clone(), aviso))
}

#[cfg(not(target_arch = "wasm32"))]
fn actualizar_si_necesario(
    actual: &mut String,
    ultima: Result<String, String>,
    instalar: impl FnOnce(&str) -> Result<(), String>,
) -> Result<(), String> {
    let ultima = ultima?;
    if ultima > *actual {
        instalar(&ultima)?;
        *actual = ultima;
    }
    Ok(())
}

#[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
fn resolver_desktop() -> Result<(BinaryPaths, String), String> {
    let mut errores = Vec::new();
    let mut candidatos = Vec::new();

    let legacy_bin = PathBuf::from("bin");
    let managed_bin = dir_binarios_gestionados_desktop();

    candidatos.push(managed_bin.join(nombre_ytdlp()));
    if let Ok(path) = which::which("yt-dlp") {
        candidatos.push(path);
    }
    candidatos.push(legacy_bin.join(nombre_ytdlp()));

    let mut mejor: Option<(BinaryPaths, String)> = None;
    for candidato in candidatos {
        if !candidato.is_file() {
            continue;
        }

        match instalador::validar_ytdlp_existente(&candidato) {
            Ok(()) => {
                let version = match version_desktop(&candidato) {
                    Ok(version) => version,
                    Err(error) => {
                        errores.push(format!("{}: {error}", candidato.display()));
                        continue;
                    }
                };
                if mejor
                    .as_ref()
                    .is_some_and(|(_, anterior)| *anterior >= version)
                {
                    continue;
                }
                let ffmpeg = ffmpeg_companero(candidato.parent())
                    .or_else(|| which::which("ffmpeg").ok())
                    .or_else(|| ffmpeg_companero(Some(&managed_bin)))
                    .or_else(|| ffmpeg_companero(Some(&legacy_bin)));
                mejor = Some((
                    BinaryPaths {
                        ytdlp: candidato,
                        ffmpeg,
                    },
                    version,
                ));
            }
            Err(e) => errores.push(format!("{}: {e}", candidato.display())),
        }
    }
    if let Some(mejor) = mejor {
        return Ok(mejor);
    }

    println!(
        "[+] yt-dlp no disponible o no válido. Descargando versión verificada en {}...",
        managed_bin.display()
    );
    let paths = descargar_fallback_github(&managed_bin).map_err(|e| {
        if errores.is_empty() {
            format!("No fue posible resolver yt-dlp: {e}")
        } else {
            format!(
                "No fue posible resolver yt-dlp. Candidatos inválidos: {}. Fallback: {e}",
                errores.join(" | ")
            )
        }
    })?;
    let version = version_desktop(&paths.ytdlp)?;
    Ok((paths, version))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn actualizacion_conserva_version_ante_fallos_y_no_degrada() {
        let mut actual = "2025.01.01".to_string();
        assert!(actualizar_si_necesario(&mut actual, Err("sin red".into()), |_| panic!()).is_err());
        assert_eq!(actual, "2025.01.01");
        assert!(
            actualizar_si_necesario(&mut actual, Ok("2026.01.01".into()), |_| Err(
                "checksum".into()
            ))
            .is_err()
        );
        assert_eq!(actual, "2025.01.01");
        actualizar_si_necesario(&mut actual, Ok("2024.01.01".into()), |_| panic!()).unwrap();
        actualizar_si_necesario(&mut actual, Ok("2026.01.01".into()), |_| Ok(())).unwrap();
        assert_eq!(actual, "2026.01.01");
    }
}

#[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
fn version_desktop(path: &Path) -> Result<String, String> {
    let mut cmd = std::process::Command::new(path);
    cmd.arg("--version");
    let salida = instalador::ejecutar_con_timeout(cmd, std::time::Duration::from_secs(45))
        .map_err(|e| e.to_string())?;
    if !salida.estado.success() || !instalador::version_ytdlp_parece_valida(&salida.stdout) {
        return Err(format!(
            "No se pudo determinar la versión de yt-dlp: {}",
            salida.stderr
        ));
    }
    Ok(salida
        .stdout
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or_default()
        .trim()
        .to_string())
}

#[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
fn nombre_ytdlp() -> &'static str {
    if cfg!(target_os = "windows") {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    }
}

#[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
fn nombre_ffmpeg() -> &'static str {
    if cfg!(target_os = "windows") {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    }
}

#[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
fn ffmpeg_companero(dir: Option<&Path>) -> Option<PathBuf> {
    let path = dir?.join(nombre_ffmpeg());
    path.is_file().then_some(path)
}

#[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
fn dir_binarios_gestionados_desktop() -> PathBuf {
    if let Some(base) = dirs::data_local_dir() {
        base.join("yt_descarga").join("bin")
    } else {
        PathBuf::from("bin")
    }
}

/// Descarga yt-dlp desde GitHub Releases y lo instala en `target_dir`.
///
/// Solo devuelve `Ok` cuando el binario ha superado la verificación SHA-256 contra el
/// `SHA2-256SUMS` de la misma release, la validación de formato/arquitectura y la ejecución
/// de `--version`, y ha sido movido atómicamente a su ruta final (ver `instalador`).
/// Un mutex serializa los intentos dentro del proceso; entre procesos, cada intento usa su
/// propio temporal y el `rename` final garantiza que el destino solo contiene binarios validados.
#[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
fn descargar_fallback_github(target_dir: &Path) -> Result<BinaryPaths, String> {
    static INSTALACION: Mutex<()> = Mutex::new(());
    // El mutex no protege datos: un pánico previo no deja estado inconsistente.
    let _guardia = INSTALACION.lock().unwrap_or_else(PoisonError::into_inner);

    let solicitud = instalador::solicitud_ytdlp(target_dir).map_err(|e| e.to_string())?;

    // Otro hilo pudo completar la instalación mientras esperábamos el mutex.
    let existente = target_dir.join(solicitud.artefacto.destino);
    let ytdlp = if existente.is_file() {
        match instalador::validar_ytdlp_existente(&existente) {
            Ok(()) => existente,
            Err(_) => instalador::instalar_desde_release(&solicitud).map_err(|e| e.to_string())?,
        }
    } else {
        instalador::instalar_desde_release(&solicitud).map_err(|e| e.to_string())?
    };

    Ok(BinaryPaths {
        ytdlp,
        ffmpeg: ffmpeg_companero(Some(target_dir)).or_else(|| which::which("ffmpeg").ok()),
    })
}

// =========================================================================
// CÓDIGO DUMMY PARA WEBASSEMBLY (Navegador)
// =========================================================================
#[cfg(target_arch = "wasm32")]
pub fn resolver_binarios() -> Result<BinaryPaths, String> {
    Ok(BinaryPaths {
        ytdlp: PathBuf::from("web_yt_dlp"),
        ffmpeg: None,
    })
}
