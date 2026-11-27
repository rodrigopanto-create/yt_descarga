#[cfg(target_arch = "wasm32")]
use crate::downloader::ejecutar_descarga;
use crate::downloader::interpretar_progreso;
#[cfg(not(target_arch = "wasm32"))]
use crate::downloader::{ejecutar_descarga_controlada, es_error_al_detener, Cancelacion};
use eframe::egui;
use std::sync::mpsc::{channel, Receiver, Sender};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{atomic::Ordering, Arc};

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
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut style = (*cc.egui_ctx.style()).clone();
        for font in style.text_styles.values_mut() {
            font.family = egui::FontFamily::Monospace;
        }
        style.spacing.item_spacing = egui::vec2(8.0, 7.0);
        style.spacing.button_padding = egui::vec2(12.0, 8.0);

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = egui::Color32::from_rgb(8, 15, 20);
        visuals.window_fill = egui::Color32::from_rgb(12, 24, 28);
        visuals.extreme_bg_color = egui::Color32::from_rgb(3, 10, 13);
        visuals.faint_bg_color = egui::Color32::from_rgb(12, 28, 29);
        visuals.selection.bg_fill = egui::Color32::from_rgb(22, 111, 87);
        visuals.selection.stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(106, 255, 195));
        visuals.text_cursor = egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(106, 255, 195));
        visuals.widgets.noninteractive.fg_stroke.color = egui::Color32::from_rgb(204, 229, 218);
        visuals.widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(14, 38, 36);
        visuals.widgets.inactive.bg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(40, 100, 82));
        visuals.widgets.inactive.fg_stroke.color = egui::Color32::from_rgb(167, 229, 202);
        visuals.widgets.hovered.weak_bg_fill = egui::Color32::from_rgb(22, 67, 55);
        visuals.widgets.hovered.bg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(106, 255, 195));
        visuals.widgets.hovered.fg_stroke.color = egui::Color32::WHITE;
        visuals.widgets.active.weak_bg_fill = egui::Color32::from_rgb(25, 86, 66);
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
            #[cfg(target_arch = "wasm32")]
            {
                false
            }
        } {
            #[cfg(not(target_arch = "wasm32"))]
            {
                self.deteniendo = false;
            }
        } else if let Some(progreso) = interpretar_progreso(msg) {
            self.progreso = progreso;
        } else {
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

        let url = self.url.trim().to_string();
        let tx = self.tx.clone();

        // -------------------------------------------------------------
        // RAMA PARA WEBASSEMBLY (NAVEGADOR)
        // -------------------------------------------------------------
        #[cfg(target_arch = "wasm32")]
        {
            wasm_bindgen_futures::spawn_local(async move {
                ejecutar_descarga(url, es_mp3, tx);
            });
        }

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
        if let Some(rx) = &self.preparacion {
            use std::sync::mpsc::TryRecvError;
            match rx.try_recv() {
                Ok(Ok(aviso)) => {
                    if let Some(aviso) = aviso {
                        self.logs.push_str(&format!("Advertencia: {aviso}\n"));
                    } else {
                        self.logs.push_str("Herramientas preparadas.\n");
                    }
                    self.preparacion = None;
                }
                Ok(Err(error)) => {
                    self.logs.push_str(&format!("Error al preparar las herramientas: {error}. Se intentará de nuevo al descargar.\n"));
                    self.preparacion = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.logs.push_str("Error: se interrumpió la preparación de herramientas. Se intentará de nuevo al descargar.\n");
                    self.preparacion = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        if self.preparacion.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() * 0.3).max(28.0));
                    ui.heading(
                        egui::RichText::new("YT_DESCARGA")
                            .monospace()
                            .color(egui::Color32::from_rgb(106, 255, 195)),
                    );
                    ui.add_space(16.0);
                    ui.spinner();
                    ui.label("Preparando herramientas y buscando actualizaciones...");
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

            ui.label(
                egui::RichText::new("YT_DESCARGA")
                    .monospace()
                    .size(24.0)
                    .strong()
                    .color(egui::Color32::from_rgb(106, 255, 195)),
            );
            ui.label(
                egui::RichText::new("DESCARGAS // AUDIO + VIDEO")
                    .small()
                    .color(egui::Color32::from_rgb(105, 175, 154)),
            );
            ui.add_space(6.0);
            ui.label(egui::RichText::new("ENLACE").strong());
            ui.add(
                egui::TextEdit::singleline(&mut self.url)
                    .hint_text("https://...")
                    .desired_width(ui.available_width()),
            );
            ui.add_space(2.0);

            #[cfg(target_os = "android")]
            let controles_disponibles = !self.esta_descargando && !self.importando_cookies;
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

                    // 3. WEBASSEMBLY
                    #[cfg(target_arch = "wasm32")]
                    {
                        self.logs.push_str(
                            "Para pegar en Web, usa Ctrl+V dentro del cuadro de texto.\n",
                        );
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
                    .add_enabled(!self.deteniendo, egui::Button::new("Detener"))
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
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Deteniendo...");
                    });
                } else if let Some(progreso) = self.progreso {
                    ui.label("Progreso de la descarga actual:");
                    ui.add(
                        egui::ProgressBar::new(progreso)
                            .desired_width(ui.available_width())
                            .show_percentage(),
                    );
                } else {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Trabajando...");
                    });
                }
                #[cfg(target_arch = "wasm32")]
                if let Some(progreso) = self.progreso {
                    ui.label("Progreso de la descarga actual:");
                    ui.add(
                        egui::ProgressBar::new(progreso)
                            .desired_width(ui.available_width())
                            .show_percentage(),
                    );
                } else {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Trabajando...");
                    });
                }
            }

            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("> CONSOLA")
                    .strong()
                    .color(egui::Color32::from_rgb(106, 255, 195)),
            );

            egui::Frame::none()
                .fill(egui::Color32::from_rgb(3, 10, 13))
                .stroke(egui::Stroke::new(
                    1.0_f32,
                    egui::Color32::from_rgb(40, 100, 82),
                ))
                .inner_margin(10.0)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    egui::ScrollArea::vertical()
                        .stick_to_bottom(true)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(egui::RichText::new(&self.logs).monospace())
                                    .wrap(true),
                            );
                        });
                });
        });
    }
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
        assert!(!app.logs.contains("__YT_DESCARGA_PROGRESS__"));

        app.recibir_mensaje("__YT_DESCARGA_PROGRESS__finished|100|100");
        assert_eq!(app.progreso, None);
        app.recibir_mensaje("__YT_DESCARGA_PROGRESS__downloading|20|100");
        app.recibir_mensaje("Descargando elemento 2 de 3.");
        assert_eq!(app.progreso, None);
        app.recibir_mensaje("Descargando elemento 2 de 3.");
        assert_eq!(app.logs.matches("Descargando elemento 2 de 3.").count(), 1);
        app.recibir_mensaje("__FIN__");
        assert!(!app.esta_descargando);
        assert_eq!(app.progreso, None);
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
