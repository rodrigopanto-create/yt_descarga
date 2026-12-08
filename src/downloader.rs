use std::sync::mpsc::Sender;

#[cfg(not(target_arch = "wasm32"))]
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

#[cfg(not(target_arch = "wasm32"))]
pub type Cancelacion = Arc<AtomicBool>;

#[cfg(not(target_arch = "wasm32"))]
const ERROR_DETENER: &str = "__ERROR_DETENER__";

#[cfg(not(target_arch = "wasm32"))]
pub fn es_error_al_detener(msg: &str) -> bool {
    msg == ERROR_DETENER
}

#[cfg(not(target_arch = "wasm32"))]
enum ResultadoProceso {
    Finalizado(std::process::ExitStatus),
    Detenido,
}

#[cfg(not(target_arch = "wasm32"))]
fn supervisar_proceso(
    mut child: std::process::Child,
    cancelacion: Cancelacion,
    tx: &Sender<String>,
) -> std::io::Result<ResultadoProceso> {
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(ResultadoProceso::Finalizado(status));
        }
        if cancelacion.load(Ordering::Acquire) {
            match detener_proceso(&mut child) {
                Ok(()) => {
                    child.wait()?;
                    return Ok(ResultadoProceso::Detenido);
                }
                Err(error) => {
                    if let Some(status) = child.try_wait()? {
                        return Ok(ResultadoProceso::Finalizado(status));
                    }
                    cancelacion.store(false, Ordering::Release);
                    let _ = tx.send(ERROR_DETENER.to_string());
                    let _ = tx.send(format!("No se pudo detener la descarga: {error}"));
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

#[cfg(all(unix, not(target_arch = "wasm32")))]
fn detener_proceso(child: &mut std::process::Child) -> std::io::Result<()> {
    let pid = i32::try_from(child.id())
        .map_err(|_| std::io::Error::other("Identificador de proceso fuera de rango"))?;
    // The child is the leader of its own process group, including ffmpeg.
    if unsafe { libc::kill(-pid, libc::SIGKILL) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

#[cfg(windows)]
fn detener_proceso(child: &mut std::process::Child) -> std::io::Result<()> {
    let output = std::process::Command::new("taskkill")
        .args(["/PID", &child.id().to_string(), "/T", "/F"])
        .output()?;
    if output.status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!(
            "taskkill terminó con {}: {} {}",
            output.status,
            String::from_utf8_lossy(&output.stdout).trim(),
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

pub fn interpretar_progreso(msg: &str) -> Option<Option<f32>> {
    let datos = msg.strip_prefix(crate::runner::ytdlp::DOWNLOAD_PROGRESS_PREFIX)?;
    let mut campos = datos.split('|');
    let estado = campos.next()?;
    let descargado = campos.next()?.parse::<u64>().ok();
    let total = campos.next()?.parse::<u64>().ok();
    if campos.next().is_some() {
        return None;
    }
    if estado != "downloading" {
        return Some(None);
    }
    Some(match (descargado, total) {
        (Some(descargado), Some(total)) if total > 0 => {
            Some((descargado as f64 / total as f64).clamp(0.0, 1.0) as f32)
        }
        _ => None,
    })
}

fn mensaje_amigable(linea: &str) -> String {
    let linea = linea.trim();
    if let Some(resto) = linea.strip_prefix("[download] Downloading item ") {
        if let Some((actual, total)) = resto.split_once(" of ") {
            return format!(
                "Descargando elemento {} de {}.",
                actual.trim(),
                total.trim()
            );
        }
    }
    if let Some(resto) = linea.strip_prefix("[download] Destination: ") {
        let nombre = std::path::Path::new(resto)
            .file_name()
            .and_then(|nombre| nombre.to_str())
            .unwrap_or(resto);
        return format!("Descargando: {nombre}");
    }
    if linea.starts_with("[Merger]")
        || linea.starts_with("[ExtractAudio]")
        || linea.starts_with("[VideoConvertor]")
        || linea.starts_with("[Fixup")
    {
        return "Procesando archivo...".to_string();
    }
    if linea.starts_with("[youtube]") || linea.starts_with("[youtube:tab]") {
        return "Preparando información del contenido...".to_string();
    }
    if let Some(resto) = linea.strip_prefix("[download] ") {
        if resto.ends_with(" has already been downloaded") {
            return "El archivo ya estaba descargado.".to_string();
        }
    }
    if let Some(resto) = linea.strip_prefix("ERROR:") {
        if resto.trim_start().starts_with("[twitter]")
            && resto.contains("No video could be found in this tweet")
        {
            return format!(
                "Error: X no devolvió un video accesible. Puede requerir sesión o no estar disponible. Detalle: {}",
                resto.trim()
            );
        }
        return format!("Error: {}", resto.trim());
    }

    if let Some(resto) = linea.strip_prefix("WARNING:") {
        return format!("Advertencia: {}", resto.trim());
    }
    if let Some(resto) = linea.strip_prefix('[') {
        if let Some((_, texto)) = resto.split_once(']') {
            return texto.trim().to_string();
        }
    }
    linea.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progreso_maneja_tamanos_conocidos_desconocidos_y_fin() {
        assert_eq!(
            interpretar_progreso("__YT_DESCARGA_PROGRESS__downloading|25|100"),
            Some(Some(0.25))
        );
        assert_eq!(
            interpretar_progreso("__YT_DESCARGA_PROGRESS__downloading|150|100"),
            Some(Some(1.0))
        );
        for datos in [
            "downloading|100|NA",
            "downloading|100|0",
            "downloading|NA|100",
            "finished|100|100",
        ] {
            assert_eq!(
                interpretar_progreso(&format!("__YT_DESCARGA_PROGRESS__{datos}")),
                Some(None)
            );
        }
        assert_eq!(interpretar_progreso("Error: conexión"), None);
    }

    #[test]
    fn mensajes_de_playlist_y_errores_son_legibles() {
        assert_eq!(
            mensaje_amigable("[download] Downloading item 2 of 8"),
            "Descargando elemento 2 de 8."
        );
        assert_eq!(
            mensaje_amigable("ERROR: conexión rechazada"),
            "Error: conexión rechazada"
        );
        assert_eq!(
            mensaje_amigable("[Merger] Merging formats into video.mp4"),
            "Procesando archivo..."
        );
        assert_eq!(
            mensaje_amigable("[other] detalle importante"),
            "detalle importante"
        );
        let mensaje =
            mensaje_amigable("ERROR: [twitter] 123: No video could be found in this tweet");
        assert!(mensaje.contains("Puede requerir sesión"));
        assert!(mensaje.contains("No video could be found in this tweet"));
    }

    #[cfg(unix)]
    #[test]
    fn detener_termina_el_proceso_y_sus_hijos() {
        use std::io::{BufRead, BufReader, Read};
        use std::os::unix::process::CommandExt;
        use std::process::{Command, Stdio};
        use std::time::{Duration, Instant};

        let mut command = Command::new("sh");
        command
            .args(["-c", "sleep 30 & echo listo; wait"])
            .stdout(Stdio::piped())
            .process_group(0);
        let mut child = command.spawn().expect("iniciar proceso de prueba");
        let mut stdout = BufReader::new(child.stdout.take().expect("stdout"));
        let mut line = String::new();
        stdout.read_line(&mut line).expect("leer estado");
        assert_eq!(line.trim(), "listo");

        let cancelacion = Arc::new(AtomicBool::new(true));
        let (tx, _) = std::sync::mpsc::channel();
        let start = Instant::now();
        assert!(matches!(
            supervisar_proceso(child, cancelacion, &tx),
            Ok(ResultadoProceso::Detenido)
        ));
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut remaining = String::new();
            let _ = done_tx.send(stdout.read_to_string(&mut remaining));
        });
        done_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("el proceso hijo mantiene el pipe abierto")
            .expect("cerrar stdout");
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn finalizar_sin_cancelacion_no_se_presenta_como_detencion() {
        let child = if cfg!(windows) {
            std::process::Command::new("cmd")
                .args(["/C", "exit", "0"])
                .spawn()
        } else {
            std::process::Command::new("true").spawn()
        }
        .expect("iniciar proceso");
        let (tx, _) = std::sync::mpsc::channel();
        assert!(matches!(
            supervisar_proceso(child, Arc::default(), &tx),
            Ok(ResultadoProceso::Finalizado(status)) if status.success()
        ));
    }
}

// -------------------------------------------------------------
// IMPLEMENTACIÓN PARA NATIVO (WINDOWS / LINUX / ANDROID)
// -------------------------------------------------------------
#[cfg(not(target_arch = "wasm32"))]
pub fn ejecutar_descarga(url: String, solo_audio: bool, tx: Sender<String>) {
    ejecutar_descarga_controlada(url, solo_audio, tx, Arc::new(AtomicBool::new(false)), None);
}

#[cfg(not(target_arch = "wasm32"))]
pub fn ejecutar_descarga_controlada(
    url: String,
    solo_audio: bool,
    tx: Sender<String>,
    cancelacion: Cancelacion,
    cookies_x: Option<std::path::PathBuf>,
) {
    use crate::runner::{
        finder::preparar_binarios, ytdlp::DOWNLOAD_COMPLETED_PREFIX, YtDlpCommand,
    };
    use std::io::{BufRead, BufReader};
    #[cfg(target_os = "android")]
    use std::path::Path;
    use std::process::Stdio;
    use std::thread;

    std::thread::spawn(move || {
        let mandar_log = |msg: &str| {
            let _ = tx.send(msg.to_string());
        };

        mandar_log("Preparando herramientas de descarga...");

        // 1. Resolver binarios (runner.rs se encarga de ubicar el entorno según la plataforma)
        let binarios = match preparar_binarios() {
            Ok((paths, aviso)) => {
                if let Some(aviso) = aviso {
                    mandar_log(&format!("Advertencia: {aviso}"));
                }
                paths
            }
            Err(e) => {
                mandar_log(&format!("Error al cargar las herramientas: {}", e));
                let _ = tx.send("__FIN__".to_string());
                return;
            }
        };

        if cancelacion.load(Ordering::Acquire) {
            mandar_log("Descarga detenida antes de iniciar.");
            let _ = tx.send("__FIN__".to_string());
            return;
        }

        // 2. Ruta de descarga destino
        #[cfg(target_os = "android")]
        let output_dir = match crate::android_downloads::prepare_download() {
            Ok(path) => path,
            Err(error) => {
                mandar_log(&format!("Error al preparar Descargas: {error}"));
                let _ = tx.send("__FIN__".to_string());
                return;
            }
        };
        #[cfg(not(target_os = "android"))]
        let output_dir = dirs::download_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
        let output_str = output_dir.to_string_lossy().to_string();

        // 3. Preparar comando (Soporte nativo para el python3_pie en Android o runner clásico en Escritorio)
        let runner = YtDlpCommand::new(binarios.ytdlp, binarios.ffmpeg);
        let mut cmd = if solo_audio {
            runner.descargar_audio(&url, &output_str)
        } else {
            runner.descargar_video(&url, &output_str)
        };
        crate::runner::ytdlp::agregar_cookies_x(&mut cmd, &url, cookies_x.as_deref());

        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }

        // 4. Ejecución con streaming de logs en tiempo real a la UI
        let proceso = if cancelacion.load(Ordering::Acquire) {
            mandar_log("Descarga detenida antes de iniciar.");
            None
        } else {
            Some(cmd.spawn())
        };
        match proceso {
            Some(Ok(mut child)) => {
                #[cfg(target_os = "android")]
                let mut published_count = 0;

                let stderr_reader = child.stderr.take().map(|stderr| {
                    let tx = tx.clone();
                    thread::spawn(move || {
                        for line in BufReader::new(stderr).lines() {
                            match line {
                                Ok(line) => {
                                    let _ = tx.send(mensaje_amigable(&line));
                                }
                                Err(error) => {
                                    let _ = tx.send(format!("Error leyendo stderr: {error}"));
                                    break;
                                }
                            }
                        }
                    })
                });

                let stdout = child.stdout.take();
                let supervisor_tx = tx.clone();
                let supervisor_cancelacion = Arc::clone(&cancelacion);
                let supervisor = thread::spawn(move || {
                    supervisar_proceso(child, supervisor_cancelacion, &supervisor_tx)
                });

                if let Some(stdout) = stdout {
                    let reader = BufReader::new(stdout);
                    for line in reader.lines() {
                        match line {
                            Ok(line) => {
                                if let Some(path) = line.strip_prefix(DOWNLOAD_COMPLETED_PREFIX) {
                                    #[cfg(target_os = "android")]
                                    match crate::android_downloads::publish_download_file(
                                        Path::new(path),
                                    ) {
                                        Ok(uri) => {
                                            published_count += 1;
                                            mandar_log(&format!(
                                                "Archivo publicado en Descargas: {uri}"
                                            ));
                                        }
                                        Err(error) => mandar_log(&format!(
                                            "Error al publicar {}: {error}",
                                            path
                                        )),
                                    }
                                    #[cfg(not(target_os = "android"))]
                                    mandar_log(&format!("Archivo descargado: {path}"));
                                } else if line
                                    .starts_with(crate::runner::ytdlp::DOWNLOAD_PROGRESS_PREFIX)
                                {
                                    mandar_log(&line);
                                } else {
                                    mandar_log(&mensaje_amigable(&line));
                                }
                            }
                            Err(error) => {
                                mandar_log(&format!("Error leyendo stdout: {error}"));
                                break;
                            }
                        }
                    }
                }

                if let Some(stderr_reader) = stderr_reader {
                    if stderr_reader.join().is_err() {
                        mandar_log("Error: el lector de stderr terminó inesperadamente.");
                    }
                }

                match supervisor.join() {
                    Ok(Ok(ResultadoProceso::Finalizado(status))) if status.success() => {
                        #[cfg(target_os = "android")]
                        if published_count == 0 {
                            mandar_log("yt-dlp terminó sin publicar archivos en Descargas.");
                        } else {
                            mandar_log(&format!(
                                "Se publicaron {published_count} archivo(s) en Descargas/yt_descarga."
                            ));
                        }
                        #[cfg(not(target_os = "android"))]
                        {
                            mandar_log(&format!("Descarga finalizada. Carpeta: {}", output_str));
                        }
                    }
                    Ok(Ok(ResultadoProceso::Finalizado(status))) => {
                        mandar_log(&format!("La descarga terminó con errores: {status}"))
                    }
                    Ok(Ok(ResultadoProceso::Detenido)) => {
                        mandar_log("Descarga detenida por el usuario.")
                    }
                    Ok(Err(error)) => mandar_log(&format!("Error al esperar la descarga: {error}")),
                    Err(_) => {
                        mandar_log("Error: el supervisor de descarga terminó inesperadamente.")
                    }
                }
            }
            Some(Err(e)) => mandar_log(&format!("Error al ejecutar la descarga: {}", e)),
            None => {}
        }

        #[cfg(target_os = "android")]
        match std::fs::remove_dir(&output_dir) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                mandar_log(&format!(
                    "Archivos temporales conservados para recuperación en {}: {error}",
                    output_dir.display()
                ));
            }
        }
        // 5. Notificar reactivación a la UI
        let _ = tx.send("__FIN__".to_string());
    });
}

// -------------------------------------------------------------
// IMPLEMENTACIÓN PARA WEBASSEMBLY (NAVEGADOR)
// -------------------------------------------------------------
#[cfg(target_arch = "wasm32")]
pub fn ejecutar_descarga(url: String, solo_audio: bool, tx: Sender<String>) {
    if web_sys::window()
        .and_then(|window| window.location().hostname().ok())
        .is_some_and(|hostname| hostname.ends_with(".github.io"))
    {
        let _ = tx.send(
            "GitHub Pages solo aloja la interfaz. Para descargar, abre el servidor Rust local en http://127.0.0.1:8082."
                .to_string(),
        );
        let _ = tx.send("__FIN__".to_string());
        return;
    }

    let mandar_log = |msg: &str| {
        let _ = tx.send(msg.to_string());
    };

    mandar_log("Enviando solicitud al servidor...");

    wasm_bindgen_futures::spawn_local(async move {
        let origin = web_sys::window()
            .and_then(|w| w.location().origin().ok())
            .unwrap_or_else(|| "http://127.0.0.1:8082".to_string());

        let api_url = format!("{}/api/download", origin);
        let client = reqwest::Client::new();
        let body = serde_json::json!({
            "url": url,
            "solo_audio": solo_audio
        });

        match client.post(&api_url).json(&body).send().await {
            Ok(resp) if resp.status().is_success() => {
                let _ = tx.send(
                    "Solicitud aceptada por la PC. Consulta el resultado de la descarga en la consola del servidor."
                        .to_string(),
                );
            }
            Ok(resp) => {
                let _ = tx.send(format!("Error del servidor: HTTP {}", resp.status()));
            }
            Err(e) => {
                let _ = tx.send(format!("Error de red: {}", e));
            }
        }

        let _ = tx.send("__FIN__".to_string());
    });
}
