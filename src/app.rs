use crate::downloader::interpretar_progreso;
#[cfg(not(target_arch = "wasm32"))]
use crate::downloader::{ejecutar_descarga_controlada, es_error_al_detener, Cancelacion};
#[cfg(not(target_arch = "wasm32"))]
use crate::runner::buscador::{Busqueda, ResultadoBusqueda};
use eframe::egui;
use std::sync::mpsc::{channel, Receiver, Sender};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{atomic::Ordering, Arc};

const NEON_CYAN: egui::Color32 = egui::Color32::from_rgb(109, 245, 190);
const NEON_MAGENTA: egui::Color32 = egui::Color32::from_rgb(110, 178, 160);
const NEON_AMBER: egui::Color32 = egui::Color32::from_rgb(255, 190, 65);
const NEON_RED: egui::Color32 = egui::Color32::from_rgb(255, 74, 112);
#[cfg(target_os = "android")]
use crate::android_yt_dlp::content_rect_top_px;
#[cfg(target_os = "android")]
use crate::platform::{
    borrar_cookies_x, elegir_cookies_x, extraer_url_compartida, importando_cookies_x,
    mensaje_cookies_x, obtener_portapapeles_jni, recibir_texto_compartido, ruta_cookies_x,
};

pub struct YtApp {
    url: String,
    logs: String,
    esta_descargando: bool,
    progreso: Option<f32>,
    etapa: String,
    mostrar_licencias: bool,
    #[cfg(not(target_arch = "wasm32"))]
    consulta: String,
    #[cfg(not(target_arch = "wasm32"))]
    resultados: Vec<ResultadoBusqueda>,
    #[cfg(not(target_arch = "wasm32"))]
    busqueda: Option<Receiver<Result<Busqueda, String>>>,
    #[cfg(target_os = "android")]
    recibir_compartidos: bool,
    #[cfg(target_os = "android")]
    tiene_cookies_x: bool,
    #[cfg(target_os = "android")]
    importando_cookies: bool,
    #[cfg(target_os = "android")]
    cookies_disponibles: bool,
    #[cfg(not(target_arch = "wasm32"))]
    cancelacion: Option<Cancelacion>,
    #[cfg(not(target_arch = "wasm32"))]
    deteniendo: bool,
    #[cfg(not(target_arch = "wasm32"))]
    preparacion: Option<Receiver<Result<Option<String>, String>>>,
    tx: Sender<String>,
    rx: Receiver<String>,
}

impl Default for YtApp {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self {
            url: String::new(),
            logs: "Aplicación iniciada...\n".to_string(),
            esta_descargando: false,
            progreso: None,
            etapa: "SISTEMA LISTO".to_string(),
            mostrar_licencias: false,
            #[cfg(not(target_arch = "wasm32"))]
            consulta: String::new(),
            #[cfg(not(target_arch = "wasm32"))]
            resultados: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            busqueda: None,
            #[cfg(target_os = "android")]
            recibir_compartidos: true,
            #[cfg(target_os = "android")]
            tiene_cookies_x: false,
            #[cfg(target_os = "android")]
            importando_cookies: false,
            #[cfg(target_os = "android")]
            cookies_disponibles: true,
            #[cfg(not(target_arch = "wasm32"))]
            cancelacion: None,
            #[cfg(not(target_arch = "wasm32"))]
            deteniendo: false,
            #[cfg(not(target_arch = "wasm32"))]
            preparacion: None,
            tx,
            rx,
        }
    }
}

impl YtApp {
    #[cfg(not(target_arch = "wasm32"))]
    fn iniciar_busqueda(&mut self, ctx: &egui::Context) {
        let consulta = self.consulta.trim();
        if consulta.is_empty() || consulta.chars().count() > 200 {
            self.logs
                .push_str("Error: Escribe una búsqueda de 1 a 200 caracteres.\n");
            return;
        }
        let consulta = consulta.to_string();
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        self.resultados.clear();
        self.busqueda = Some(rx);
        std::thread::spawn(move || {
            let resultado = crate::runner::buscador::buscar(&consulta);
            let _ = tx.send(resultado);
            ctx.request_repaint();
        });
    }

    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut style = (*cc.egui_ctx.style()).clone();
        for font in style.text_styles.values_mut() {
            font.family = egui::FontFamily::Monospace;
        }
        style.spacing.item_spacing = egui::vec2(8.0, 7.0);
        style.spacing.button_padding = egui::vec2(12.0, 8.0);

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = egui::Color32::from_rgb(5, 14, 21);
        visuals.window_fill = egui::Color32::from_rgb(5, 14, 21);
        visuals.extreme_bg_color = egui::Color32::from_rgb(1, 12, 14);
        visuals.faint_bg_color = egui::Color32::from_rgb(12, 39, 35);
        visuals.selection.bg_fill = egui::Color32::from_rgb(26, 105, 83);
        visuals.selection.stroke = egui::Stroke::new(1.0_f32, NEON_CYAN);
        visuals.text_cursor = egui::Stroke::new(2.0_f32, NEON_CYAN);
        visuals.widgets.noninteractive.fg_stroke.color = egui::Color32::from_rgb(218, 227, 247);
        visuals.widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(12, 39, 35);
        visuals.widgets.inactive.bg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(54, 118, 102));
        visuals.widgets.inactive.fg_stroke.color = egui::Color32::from_rgb(174, 231, 211);
        visuals.widgets.hovered.weak_bg_fill = egui::Color32::from_rgb(22, 66, 54);
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, NEON_CYAN);
        visuals.widgets.hovered.fg_stroke.color = egui::Color32::WHITE;
        visuals.widgets.active.weak_bg_fill = egui::Color32::from_rgb(26, 105, 83);
        visuals.widgets.active.bg_stroke = visuals.widgets.hovered.bg_stroke;
        visuals.widgets.active.fg_stroke.color = egui::Color32::WHITE;
        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
        ] {
            widget.rounding = egui::Rounding::same(2.0);
        }
        style.visuals = visuals;
        cc.egui_ctx.set_style(style);
        #[cfg(target_os = "android")]
        let mut app = {
            let mut app = Self::default();
            match ruta_cookies_x() {
                Ok(ruta) => app.tiene_cookies_x = ruta.is_some(),
                Err(error) => {
                    log::error!("{error}");
                    app.logs.push_str(&format!("{error}\n"));
                    app.cookies_disponibles = false;
                }
            }
            app
        };
        #[cfg(not(target_os = "android"))]
        let mut app = Self::default();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (tx, rx) = channel();
            let ctx = cc.egui_ctx.clone();
            app.preparacion = Some(rx);
            std::thread::spawn(move || {
                let resultado = crate::runner::finder::preparar_binarios().map(|(_, aviso)| aviso);
                let _ = tx.send(resultado);
                ctx.request_repaint();
            });
        }
        app
    }

    fn recibir_mensaje(&mut self, msg: &str) {
        if msg == "__FIN__" {
            self.esta_descargando = false;
            self.progreso = None;
            #[cfg(not(target_arch = "wasm32"))]
            {
                self.cancelacion = None;
                self.deteniendo = false;
            }
        } else if {
            #[cfg(not(target_arch = "wasm32"))]
            {
                es_error_al_detener(msg)
            }
        } {
            #[cfg(not(target_arch = "wasm32"))]
            {
                self.deteniendo = false;
            }
        } else if let Some(progreso) = interpretar_progreso(msg) {
            self.progreso = progreso;
            let estado = msg
                .strip_prefix(crate::runner::ytdlp::DOWNLOAD_PROGRESS_PREFIX)
                .and_then(|datos| datos.split('|').next())
                .unwrap_or_default();
            self.etapa = if estado == "finished" {
                "FINALIZANDO ARCHIVO".to_string()
            } else {
                "DESCARGANDO ARCHIVO".to_string()
            };
        } else {
            if let Some(etapa) = etapa_para_mensaje(msg) {
                self.etapa = etapa.to_string();
            }
            if msg.starts_with("Procesando archivo")
                || msg.starts_with("Descargando elemento ")
                || msg.starts_with("Archivo publicado")
                || msg.starts_with("Archivo descargado")
            {
                self.progreso = None;
            }
            if !msg.is_empty() && self.logs.lines().last() != Some(msg) {
                self.logs.push_str(msg);
                self.logs.push('\n');
            }
        }
    }

    fn descargar(&mut self, es_mp3: bool) {
        if self.url.trim().is_empty() {
            self.logs.push_str("Error: Ingresa una URL válida.\n");
            return;
        }

        #[cfg(target_os = "android")]
        let cookies_x = if self.tiene_cookies_x {
            match ruta_cookies_x() {
                Ok(Some(ruta)) => Some(ruta),
                Ok(None) => {
                    self.tiene_cookies_x = false;
                    self.logs
                        .push_str("Ya no están disponibles las cookies de X.\n");
                    return;
                }
                Err(error) => {
                    log::error!("{error}");
                    self.logs.push_str(&format!("{error}\n"));
                    return;
                }
            }
        } else {
            None
        };
        #[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
        let cookies_x = None;

        let tipo = if es_mp3 { "MP3" } else { "MP4" };
        self.logs
            .push_str(&format!("Solicitando archivo {}...\n", tipo));
        self.esta_descargando = true;
        self.progreso = None;
        self.etapa = "PREPARANDO DESCARGA".to_string();

        let url = self.url.trim().to_string();
        let tx = self.tx.clone();

        // -------------------------------------------------------------
        // RAMA PARA ESCRITORIO Y ANDROID (HILOS NATIVOS)
        // -------------------------------------------------------------
        #[cfg(not(target_arch = "wasm32"))]
        {
            let cancelacion = Arc::default();
            self.cancelacion = Some(Arc::clone(&cancelacion));
            self.deteniendo = false;
            ejecutar_descarga_controlada(url, es_mp3, tx, cancelacion, cookies_x);
        }
    }
}

impl eframe::App for YtApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(target_os = "android")]
        if self.recibir_compartidos {
            loop {
                match recibir_texto_compartido() {
                    Ok(Some(texto)) => {
                        if let Some(url) = extraer_url_compartida(&texto) {
                            self.url = url;
                            self.logs.push_str(
                                "Enlace compartido recibido. Elige MP3 o MP4 para descargar.\n",
                            );
                        } else {
                            self.logs.push_str(
                                "El texto compartido no contiene un enlace HTTP válido.\n",
                            );
                        }
                    }
                    Ok(None) => break,
                    Err(error) => {
                        log::error!("{error}");
                        self.logs.push_str(&format!("{error}\n"));
                        self.recibir_compartidos = false;
                        break;
                    }
                }
            }
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }

        #[cfg(target_os = "android")]
        if self.cookies_disponibles {
            let resultado = (|| -> Result<(), String> {
                self.importando_cookies = importando_cookies_x()?;
                while let Some(mensaje) = mensaje_cookies_x()? {
                    self.logs.push_str(&mensaje);
                    self.logs.push('\n');
                    self.tiene_cookies_x = ruta_cookies_x()?.is_some();
                }
                Ok(())
            })();
            if let Err(error) = resultado {
                log::error!("{error}");
                self.logs.push_str(&format!("{error}\n"));
                self.cookies_disponibles = false;
            }
        }

        // Recibir mensajes de progreso
        while let Ok(msg) = self.rx.try_recv() {
            self.recibir_mensaje(&msg);
        }

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(rx) = &self.busqueda {
            match rx.try_recv() {
                Ok(Ok(busqueda)) => {
                    if let Some(aviso) = busqueda.aviso {
                        self.logs.push_str(&format!("Advertencia: {aviso}\n"));
                    }
                    if busqueda.resultados.is_empty() {
                        self.logs.push_str("No se encontraron resultados.\n");
                    } else {
                        self.logs
                            .push_str("Selecciona un resultado para descargar.\n");
                    }
                    self.resultados = busqueda.resultados;
                    self.busqueda = None;
                }
                Ok(Err(error)) => {
                    self.logs.push_str(&format!("Error de búsqueda: {error}\n"));
                    self.busqueda = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.logs.push_str("Error: se interrumpió la búsqueda.\n");
                    self.busqueda = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(rx) = &self.preparacion {
            use std::sync::mpsc::TryRecvError;
            match rx.try_recv() {
                Ok(Ok(aviso)) => {
                    if let Some(aviso) = aviso {
                        self.logs.push_str(&format!("Advertencia: {aviso}\n"));
                    } else {
                        self.logs.push_str("Herramientas preparadas.\n");
                    }
                    self.etapa = "SISTEMA LISTO".to_string();
                    self.preparacion = None;
                }
                Ok(Err(error)) => {
                    self.logs.push_str(&format!("Error al preparar las herramientas: {error}. Se intentará de nuevo al descargar.\n"));
                    self.etapa = "HERRAMIENTAS PENDIENTES".to_string();
                    self.preparacion = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.logs.push_str("Error: se interrumpió la preparación de herramientas. Se intentará de nuevo al descargar.\n");
                    self.etapa = "HERRAMIENTAS PENDIENTES".to_string();
                    self.preparacion = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        if self.preparacion.is_some() {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() * 0.16).max(28.0));
                    ui.label(
                        egui::RichText::new("YT_DESCARGA")
                            .monospace()
                            .size(26.0)
                            .color(NEON_CYAN),
                    );
                    ui.add_space(20.0);
                    barra_espera(ui);
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(
                            "Preparando herramientas y buscando actualizaciones...",
                        )
                        .monospace()
                        .color(egui::Color32::from_rgb(207, 228, 223)),
                    );
                });
            });
            return;
        }

        if self.esta_descargando {
            ctx.request_repaint();
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            #[cfg(target_os = "android")]
            {
                let top_px = content_rect_top_px() as f32;
                let top_pts = top_px / ctx.pixels_per_point();
                let inset = top_pts.max(28.0);
                ui.add_space(inset + 8.0);
            }

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("YT_DESCARGA")
                            .monospace()
                            .size(24.0)
                            .strong()
                            .color(NEON_CYAN),
                    );
                    ui.label(
                        egui::RichText::new("DESCARGAS // AUDIO + VIDEO")
                            .small()
                            .color(NEON_MAGENTA),
                    );
                });
                if ui.button("LICENCIAS").clicked() {
                    self.mostrar_licencias = true;
                }
            });
            ui.add_space(10.0);
            #[cfg(not(target_arch = "wasm32"))]
            {
                ui.label(egui::RichText::new("BUSCAR EN YOUTUBE").strong().color(egui::Color32::WHITE));
                let disponible = self.busqueda.is_none() && !self.esta_descargando;
                ui.horizontal(|ui| {
                    let ancho = (ui.available_width() - 105.0).max(40.0);
                    ui.add_enabled(disponible, egui::TextEdit::singleline(&mut self.consulta)
                        .hint_text("Artista, canción o video").desired_width(ancho));
                    if ui.add_enabled(disponible, egui::Button::new("BUSCAR")).clicked() {
                        self.iniciar_busqueda(ctx);
                    }
                });
                if self.busqueda.is_some() {
                    ui.label("Buscando en YouTube...");
                    barra_espera(ui);
                }
                if !self.resultados.is_empty() {
                    ui.label(egui::RichText::new("RESULTADOS").color(NEON_CYAN));
                    let mut elegido = None;
                    egui::ScrollArea::vertical().id_source("resultados_busqueda").max_height(150.0).show(ui, |ui| {
                        for (indice, resultado) in self.resultados.iter().enumerate() {
                            let texto = format!("{} — {}", resultado.titulo, resultado.canal);
                            if ui.add_enabled(disponible, egui::Button::new(texto).wrap(true)).clicked() {
                                elegido = Some(indice);
                            }
                        }
                    });
                    if let Some(indice) = elegido {
                        self.url = self.resultados[indice].url.clone();
                        self.resultados.clear();
                        self.logs.push_str("Resultado seleccionado. Elige MP3 o MP4.\n");
                    }
                }
                ui.add_space(8.0);
            }
            ui.label(
                egui::RichText::new("ENLACE")
                    .strong()
                    .color(egui::Color32::WHITE),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.url)
                    .hint_text("https://...")
                    .desired_width(ui.available_width()),
            );
            ui.add_space(2.0);

            #[cfg(target_os = "android")]
            let controles_disponibles = !self.esta_descargando && !self.importando_cookies && self.busqueda.is_none();
            #[cfg(not(target_os = "android"))]
            let controles_disponibles = !self.esta_descargando;
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(controles_disponibles, egui::Button::new("PEGAR"))
                    .clicked()
                {
                    // 1. ESCRITORIO NATIVO
                    #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
                    {
                        self.logs
                            .push_str("Usa Ctrl+V directamente en la casilla de URL.\n");
                    }

                    // 2. ANDROID NATIVO (JNI)
                    #[cfg(target_os = "android")]
                    {
                        if let Some(txt) = obtener_portapapeles_jni() {
                            if !txt.is_empty() {
                                self.url = txt;
                                self.logs.push_str("Enlace pegado desde el portapapeles.\n");
                            } else {
                                self.logs.push_str("El portapapeles está vacío.\n");
                            }
                        } else {
                            self.logs
                                .push_str("No se pudo leer el portapapeles vía JNI.\n");
                        }
                    }

                }

                if ui
                    .add_enabled(controles_disponibles, egui::Button::new("MP3"))
                    .clicked()
                {
                    self.descargar(true);
                }

                if ui
                    .add_enabled(controles_disponibles, egui::Button::new("MP4"))
                    .clicked()
                {
                    self.descargar(false);
                }
            });

            #[cfg(target_os = "android")]
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        controles_disponibles && self.cookies_disponibles,
                        egui::Button::new("IMPORTAR SESIÓN X"),
                    )
                    .clicked()
                {
                    match elegir_cookies_x() {
                        Ok(()) => self.importando_cookies = true,
                        Err(error) => {
                            log::error!("{error}");
                            self.logs.push_str(&format!("{error}\n"));
                        }
                    }
                }
                if self.tiene_cookies_x
                    && ui
                        .add_enabled(
                            controles_disponibles && self.cookies_disponibles,
                            egui::Button::new("BORRAR SESIÓN X"),
                        )
                        .clicked()
                {
                    match borrar_cookies_x() {
                        Ok(()) => {
                            self.tiene_cookies_x = false;
                            self.logs.push_str("Sesión de X eliminada.\n");
                        }
                        Err(error) => {
                            log::error!("{error}");
                            self.logs.push_str(&format!("{error}\n"));
                        }
                    }
                }
            });

            if self.esta_descargando {
                ui.add_space(10.0);
                #[cfg(not(target_arch = "wasm32"))]
                if ui
                    .add_enabled(
                        !self.deteniendo,
                        egui::Button::new("Detener"),
                    )
                    .clicked()
                {
                    if let Some(cancelacion) = &self.cancelacion {
                        cancelacion.store(true, Ordering::Release);
                        self.deteniendo = true;
                        self.progreso = None;
                        self.logs.push_str(
                            "Solicitando detener la descarga. Si se están preparando herramientas, espera a que termine la preparación.\n",
                        );
                    }
                }
                #[cfg(not(target_arch = "wasm32"))]
                if self.deteniendo {
                    ui.label(egui::RichText::new("DETENIENDO PROCESO...").strong().color(NEON_AMBER));
                    barra_espera(ui);
                } else {
                    mostrar_progreso(ui, &self.etapa, self.progreso);
                }
            }

            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("> CONSOLA")
                    .strong()
                    .color(NEON_CYAN),
            );

            egui::Frame::none()
                .fill(egui::Color32::from_rgb(1, 12, 14))
                .stroke(egui::Stroke::new(
                    1.0_f32,
                    egui::Color32::from_rgb(54, 118, 102),
                ))
                .inner_margin(10.0)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    egui::ScrollArea::vertical()
                        .stick_to_bottom(true)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for linea in self.logs.lines() {
                                let color = color_de_log(linea);
                                ui.label(
                                    egui::RichText::new(linea)
                                        .monospace()
                                        .size(12.0)
                                        .color(color),
                                );
                            }
                        });
                });
        });
        if self.mostrar_licencias {
            egui::Window::new("Licencias multimedia")
                .open(&mut self.mostrar_licencias)
                .vscroll(true)
                .show(ctx, |ui| {
                    ui.label("Esta aplicación utiliza FFmpeg 8.0.3 (LGPL 2.1 o posterior) y LAME 3.100 (LGPL 2).");
                    ui.label("Las fuentes y los materiales para reconstrucción y reenlace deben acompañar la distribución del APK.");
                    ui.hyperlink_to(
                        "Releases y materiales de fuentes",
                        "https://github.com/rodrigopanto-create/yt_descarga/releases",
                    );
                    ui.collapsing("Licencia FFmpeg (LGPL 2.1)", |ui| {
                        ui.label(include_str!("../assets/android-licenses/FFmpeg-LGPL-2.1.txt"));
                    });
                    ui.collapsing("Licencia LAME (LGPL 2)", |ui| {
                        ui.label(include_str!("../assets/android-licenses/LAME-LGPL-2.txt"));
                    });
                    ui.collapsing("Avisos de FFmpeg", |ui| {
                        ui.label(include_str!("../assets/android-licenses/FFmpeg-LICENSE.txt"));
                    });
                });
        }
    }
}

fn etapa_para_mensaje(msg: &str) -> Option<&'static str> {
    if msg.starts_with("Preparando herramientas") || msg.starts_with("HERRAMIENTAS") {
        Some("PREPARANDO HERRAMIENTAS")
    } else if msg.starts_with("Enviando solicitud") {
        Some("CONECTANDO CON EL SERVIDOR")
    } else if msg.starts_with("Preparando información") {
        Some("ANALIZANDO ENLACE")
    } else if msg.starts_with("Descargando elemento ") {
        Some("DESCARGANDO LISTA")
    } else if msg.starts_with("Descargando:") {
        Some("DESCARGANDO ARCHIVO")
    } else if msg.starts_with("Procesando archivo") {
        Some("PROCESANDO ARCHIVO")
    } else if msg.starts_with("Archivo descargado")
        || msg.starts_with("Archivo publicado")
        || msg.starts_with("Descarga finalizada")
        || msg.starts_with("Se publicaron ")
    {
        Some("DESCARGA COMPLETADA")
    } else if msg.to_lowercase().contains("detenid") {
        Some("PROCESO DETENIDO")
    } else if msg.starts_with("No se pudo detener") {
        Some("ERROR AL DETENER")
    } else if msg.starts_with("Error") || msg.starts_with("La descarga terminó con errores") {
        Some("ERROR EN EL PROCESO")
    } else if msg.starts_with("Advertencia") {
        Some("AVISO")
    } else if msg.starts_with("Solicitando archivo") {
        Some("PREPARANDO DESCARGA")
    } else {
        None
    }
}

fn color_de_log(linea: &str) -> egui::Color32 {
    if linea.starts_with("Error")
        || linea.starts_with("La descarga terminó con errores")
        || linea.starts_with("No se pudo detener")
    {
        NEON_RED
    } else if linea.starts_with("Advertencia") {
        NEON_AMBER
    } else if linea.starts_with("Descarga finalizada")
        || linea.starts_with("Archivo descargado")
        || linea.starts_with("Archivo publicado")
        || linea.starts_with("Se publicaron ")
    {
        NEON_CYAN
    } else {
        egui::Color32::from_rgb(198, 207, 231)
    }
}

fn mostrar_progreso(ui: &mut egui::Ui, etapa: &str, progreso: Option<f32>) {
    if let Some(progreso) = progreso {
        ui.label("Progreso de la descarga actual:");
        ui.label(egui::RichText::new(etapa).small().color(NEON_MAGENTA));
        ui.add(
            egui::ProgressBar::new(progreso)
                .desired_width(ui.available_width())
                .fill(egui::Color32::from_rgb(26, 105, 83))
                .show_percentage(),
        );
    } else {
        ui.label(format!("Trabajando... {etapa}"));
        barra_espera(ui);
    }
}

fn barra_espera(ui: &mut egui::Ui) {
    let ancho = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ancho, 10.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 3.0, egui::Color32::from_rgb(1, 12, 14));
    let fase = (ui.input(|i| i.time) * 0.65).rem_euclid(2.0) as f32;
    let posicion = if fase <= 1.0 { fase } else { 2.0 - fase };
    let longitud = (rect.width() * 0.18).max(8.0).min(rect.width());
    let centro = rect.left() + longitud / 2.0 + posicion * (rect.width() - longitud);
    for (escala, color) in [
        (1.0, egui::Color32::from_rgb(13, 61, 48)),
        (0.65, egui::Color32::from_rgb(26, 105, 83)),
        (0.3, NEON_CYAN),
    ] {
        let luz = egui::Rect::from_center_size(
            egui::pos2(centro, rect.center().y),
            egui::vec2(longitud * escala, rect.height()),
        );
        ui.painter().rect_filled(luz, 3.0, color);
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(33));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_progreso_se_actualiza_sin_llenar_el_log_y_se_reinicia() {
        let mut app = YtApp {
            esta_descargando: true,
            ..YtApp::default()
        };
        app.recibir_mensaje("__YT_DESCARGA_PROGRESS__downloading|50|100");
        assert_eq!(app.progreso, Some(0.5));
        assert_eq!(app.etapa, "DESCARGANDO ARCHIVO");
        assert!(!app.logs.contains("__YT_DESCARGA_PROGRESS__"));

        app.recibir_mensaje("__YT_DESCARGA_PROGRESS__finished|100|100");
        assert_eq!(app.progreso, None);
        assert_eq!(app.etapa, "FINALIZANDO ARCHIVO");
        app.recibir_mensaje("__YT_DESCARGA_PROGRESS__downloading|20|100");
        app.recibir_mensaje("Descargando elemento 2 de 3.");
        assert_eq!(app.progreso, None);
        assert_eq!(app.etapa, "DESCARGANDO LISTA");
        app.recibir_mensaje("Descargando elemento 2 de 3.");
        assert_eq!(app.logs.matches("Descargando elemento 2 de 3.").count(), 1);
        app.recibir_mensaje("__FIN__");
        assert!(!app.esta_descargando);
        assert_eq!(app.progreso, None);
    }

    #[test]
    fn los_mensajes_actualizan_la_etapa_y_se_clasifican_por_severidad() {
        let mut app = YtApp::default();
        app.recibir_mensaje("Preparando información del contenido...");
        assert_eq!(app.etapa, "ANALIZANDO ENLACE");
        app.recibir_mensaje("Advertencia: usando una versión anterior.");
        assert_eq!(app.etapa, "AVISO");
        app.recibir_mensaje("Error: conexión rechazada");
        assert_eq!(app.etapa, "ERROR EN EL PROCESO");
        assert_eq!(color_de_log("Error: conexión"), NEON_RED);
        assert_eq!(color_de_log("Advertencia: retraso"), NEON_AMBER);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn error_de_cancelacion_permite_reintentar_y_fin_limpia_el_estado() {
        let mut app = YtApp {
            esta_descargando: true,
            deteniendo: true,
            cancelacion: Some(Arc::default()),
            ..YtApp::default()
        };
        app.recibir_mensaje("__ERROR_DETENER__");
        assert!(!app.deteniendo);
        assert!(!app.logs.contains("__ERROR_DETENER__"));
        assert!(app.esta_descargando);
        app.recibir_mensaje("__FIN__");
        assert!(!app.esta_descargando);
        assert!(app.cancelacion.is_none());
    }
}
