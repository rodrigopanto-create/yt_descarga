use super::ffmpeg::inyectar_ffmpeg;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const DOWNLOAD_COMPLETED_PREFIX: &str = "__YT_DESCARGA_FILE__";
pub const DOWNLOAD_PROGRESS_PREFIX: &str = "__YT_DESCARGA_PROGRESS__";

pub struct YtDlpCommand {
    binary_path: PathBuf,
    ffmpeg_path: Option<PathBuf>,
}

/// Prepara el comando base adaptado a la plataforma.
/// En Android, invoca el intérprete a través de /system/bin/sh para respetar W^X.
pub fn crear_comando_ytdlp(ytdlp_path: &Path) -> Command {
    #[cfg(target_os = "android")]
    {
        let mut cmd = Command::new("/system/bin/sh");
        cmd.arg(ytdlp_path);
        cmd
    }

    #[cfg(not(target_os = "android"))]
    {
        Command::new(ytdlp_path)
    }
}

pub fn agregar_cookies_x(cmd: &mut Command, url: &str, cookies: Option<&Path>) {
    let Some(cookies) = cookies else {
        return;
    };
    let Ok(url) = reqwest::Url::parse(url) else {
        return;
    };
    let Some(host) = url.host_str() else {
        return;
    };
    // Las cookies representan una sesión: HTTPS protege su transporte y el límite
    // de dominio evita adjuntarlas a nombres engañosos como x.com.ejemplo.org.
    // El host lo proporciona el parser de URL, no una búsqueda en el texto completo.
    if url.scheme() == "https"
        && (host == "x.com"
            || host.ends_with(".x.com")
            || host == "twitter.com"
            || host.ends_with(".twitter.com"))
    {
        cmd.arg("--cookies").arg(cookies);
    }
}

impl YtDlpCommand {
    pub fn new(binary_path: PathBuf, ffmpeg_path: Option<PathBuf>) -> Self {
        Self {
            binary_path,
            ffmpeg_path,
        }
    }

    /// Configura y retorna el Command para extracción de audio (MP3).
    pub fn descargar_audio(&self, url: &str, output_dir: &str) -> Command {
        let mut cmd = crear_comando_ytdlp(&self.binary_path);

        cmd.arg("-x")
            .arg("--audio-format")
            .arg("mp3")
            .arg("--audio-quality")
            .arg("0") // Máxima calidad VBR
            .arg("--yes-playlist")
            .arg("--no-warnings")
            .arg("--restrict-filenames")
            .arg("--newline") // Esencial para el parsing en tiempo real del mpsc en downloader.rs
            .arg("--no-quiet")
            .arg("--progress")
            .arg("--progress-template")
            .arg(format!(
                "download:{DOWNLOAD_PROGRESS_PREFIX}%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes,progress.total_bytes_estimate)s"
            ))
            .arg("--print")
            .arg(format!(
                "after_move:{DOWNLOAD_COMPLETED_PREFIX}%(filepath)s"
            ))
            .arg("--extractor-args")
            .arg("youtube:player_client=android")
            .arg("-f")
            .arg("ba/b")
            .arg("-o")
            .arg(format!("{}/%(title)s.%(ext)s", output_dir))
            .arg(url);

        inyectar_ffmpeg(&mut cmd, &self.ffmpeg_path);
        cmd
    }

    /// Configura y retorna el Command para descarga de video combinando mejor video + audio.
    pub fn descargar_video(&self, url: &str, output_dir: &str) -> Command {
        let mut cmd = crear_comando_ytdlp(&self.binary_path);

        cmd.arg("-f")
            .arg("bv*+ba/b")
            .arg("--yes-playlist")
            .arg("--no-warnings")
            .arg("--restrict-filenames")
            .arg("--newline") // Vital para el flujo de logs hacia la UI
            .arg("--no-quiet")
            .arg("--progress")
            .arg("--progress-template")
            .arg(format!(
                "download:{DOWNLOAD_PROGRESS_PREFIX}%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes,progress.total_bytes_estimate)s"
            ))
            .arg("--print")
            .arg(format!(
                "after_move:{DOWNLOAD_COMPLETED_PREFIX}%(filepath)s"
            ))
            .arg("--extractor-args")
            .arg("youtube:player_client=android")
            .arg("-o")
            .arg(format!("{}/%(title)s.%(ext)s", output_dir))
            .arg(url);

        inyectar_ffmpeg(&mut cmd, &self.ffmpeg_path);
        cmd
    }

    /// Método genérico para comandos personalizados o metadatos si se requiere expandir.
    pub fn obtener_info(&self, url: &str) -> Command {
        let mut cmd = crear_comando_ytdlp(&self.binary_path);

        cmd.arg("--dump-json")
            .arg("--no-playlist")
            .arg("--extractor-args")
            .arg("youtube:player_client=android")
            .arg(url);

        cmd
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(command: &Command) -> Vec<String> {
        command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn audio_y_video_descargan_playlists_y_reportan_archivos_completados() {
        let runner = YtDlpCommand::new(PathBuf::from("yt-dlp"), None);
        let commands = [
            runner.descargar_audio("https://example.test/playlist", "/downloads"),
            runner.descargar_video("https://example.test/playlist", "/downloads"),
        ];

        for command in commands {
            let args = args(&command);
            assert!(args.iter().any(|arg| arg == "--yes-playlist"));
            assert!(!args.iter().any(|arg| arg == "--no-playlist"));
            assert!(args.windows(2).any(|pair| {
                pair[0] == "--print"
                    && pair[1] == format!("after_move:{DOWNLOAD_COMPLETED_PREFIX}%(filepath)s")
            }));
            assert!(args.iter().any(|arg| arg == "--progress"));
            assert!(args.windows(2).any(|pair| {
                pair[0] == "--progress-template"
                    && pair[1]
                        == format!("download:{DOWNLOAD_PROGRESS_PREFIX}%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes,progress.total_bytes_estimate)s")
            }));
        }
    }

    #[test]
    fn cookies_solo_se_agregan_a_enlaces_seguros_de_x() {
        let cookies = Path::new("/private/x-cookies.txt");
        for url in [
            "https://x.com/user/status/123",
            "https://www.twitter.com/user/status/123",
        ] {
            let mut command = Command::new("yt-dlp");
            agregar_cookies_x(&mut command, url, Some(cookies));
            assert_eq!(args(&command), vec!["--cookies", "/private/x-cookies.txt"]);
        }
        for url in [
            "http://x.com/user/status/123",
            "https://x.com.evil.test/status/123",
            "https://x.com@evil.test/status/123",
            "https://youtube.com/watch?v=123",
            "no es una URL",
        ] {
            let mut command = Command::new("yt-dlp");
            agregar_cookies_x(&mut command, url, Some(cookies));
            assert!(args(&command).is_empty(), "{url}");
        }
    }
}
