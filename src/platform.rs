#[cfg(target_os = "android")]
pub fn obtener_portapapeles_jni() -> Option<String> {
    use jni::objects::JObject;

    let ctx = ndk_context::android_context();
    let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;

    let raw_context = ctx.context() as *mut jni::sys::_jobject;
    let activity = unsafe { JObject::from_raw(raw_context) };

    let clipboard_service_str = env.new_string("clipboard").ok()?;
    let clipboard_mgr = env
        .call_method(
            &activity,
            "getSystemService",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            &[(&clipboard_service_str).into()],
        )
        .ok()?
        .l()
        .ok()?;

    if clipboard_mgr.is_null() {
        return None;
    }

    let primary_clip = env
        .call_method(
            &clipboard_mgr,
            "getPrimaryClip",
            "()Landroid/content/ClipData;",
            &[],
        )
        .ok()?
        .l()
        .ok()?;

    if primary_clip.is_null() {
        return None;
    }

    let item = env
        .call_method(
            &primary_clip,
            "getItemAt",
            "(I)Landroid/content/ClipData$Item;",
            &[0.into()],
        )
        .ok()?
        .l()
        .ok()?;

    if item.is_null() {
        return None;
    }

    let char_seq = env
        .call_method(
            &item,
            "coerceToText",
            "(Landroid/content/Context;)Ljava/lang/CharSequence;",
            &[(&activity).into()],
        )
        .ok()?
        .l()
        .ok()?;

    if char_seq.is_null() {
        return None;
    }

    let string_obj = env
        .call_method(&char_seq, "toString", "()Ljava/lang/String;", &[])
        .ok()?
        .l()
        .ok()?;
    let rust_str: String = env.get_string((&string_obj).into()).ok()?.into();
    Some(rust_str)
}

#[cfg(target_os = "android")]
pub fn recibir_texto_compartido() -> Result<Option<String>, String> {
    llamar_android_texto("takeSharedText")
}

#[cfg(target_os = "android")]
pub fn mensaje_cookies_x() -> Result<Option<String>, String> {
    llamar_android_texto("takeCookieMessage")
}

#[cfg(target_os = "android")]
pub fn ruta_cookies_x() -> Result<Option<std::path::PathBuf>, String> {
    llamar_android_texto("getXCookiesPath").map(|ruta| ruta.map(Into::into))
}

#[cfg(target_os = "android")]
pub fn importando_cookies_x() -> Result<bool, String> {
    match llamar_android_texto("cookieImportState")?.as_deref() {
        Some("importando") => Ok(true),
        Some("listo") => Ok(false),
        _ => Err("Estado de importación de cookies de X no válido.".into()),
    }
}

#[cfg(target_os = "android")]
pub fn elegir_cookies_x() -> Result<(), String> {
    llamar_android_void("chooseXCookies")
}

#[cfg(target_os = "android")]
pub fn borrar_cookies_x() -> Result<(), String> {
    llamar_android_void("deleteXCookies")
}

#[cfg(target_os = "android")]
fn llamar_android_texto(metodo: &str) -> Result<Option<String>, String> {
    use jni::objects::{JObject, JString};

    let ctx = ndk_context::android_context();
    let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }.map_err(|e| e.to_string())?;
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    let activity = unsafe { JObject::from_raw(ctx.context().cast()) };
    let result = (|| -> jni::errors::Result<Option<String>> {
        let text = env
            .call_method(&activity, metodo, "()Ljava/lang/String;", &[])?
            .l()?;
        if text.is_null() {
            return Ok(None);
        }
        let text = JString::from(text);
        let value: String = env.get_string(&text)?.into();
        Ok(Some(value))
    })();

    if result.is_err() && env.exception_check().map_err(|e| e.to_string())? {
        env.exception_describe().map_err(|e| e.to_string())?;
        env.exception_clear().map_err(|e| e.to_string())?;
    }
    result.map_err(|e| format!("Error al comunicarse con Android ({metodo}): {e}"))
}

#[cfg(target_os = "android")]
fn llamar_android_void(metodo: &str) -> Result<(), String> {
    use jni::objects::JObject;

    let ctx = ndk_context::android_context();
    let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }.map_err(|e| e.to_string())?;
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    let activity = unsafe { JObject::from_raw(ctx.context().cast()) };
    let result = env.call_method(&activity, metodo, "()V", &[]).map(|_| ());
    if result.is_err() && env.exception_check().map_err(|e| e.to_string())? {
        env.exception_describe().map_err(|e| e.to_string())?;
        env.exception_clear().map_err(|e| e.to_string())?;
    }
    result.map_err(|e| format!("Error al comunicarse con Android ({metodo}): {e}"))
}

#[cfg(any(target_os = "android", test))]
pub fn extraer_url_compartida(texto: &str) -> Option<String> {
    for (pos, _) in texto.match_indices("http") {
        let candidato = texto[pos..]
            .split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\''))
            .next()?
            .trim_end_matches([',', '.', '!', '?', ';', ':']);
        let candidato = candidato.trim_end_matches(|c| {
            matches!(c, ')' | ']' | '}')
                && candidato.matches(c).count()
                    > candidato
                        .matches(match c {
                            ')' => '(',
                            ']' => '[',
                            _ => '{',
                        })
                        .count()
        });
        if let Ok(url) = reqwest::Url::parse(candidato) {
            if matches!(url.scheme(), "http" | "https") && url.host_str().is_some() {
                return Some(candidato.to_owned());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::extraer_url_compartida;

    #[test]
    fn extrae_enlaces_de_texto_compartido() {
        assert_eq!(
            extraer_url_compartida("Mira esto: https://youtu.be/abc?si=123"),
            Some("https://youtu.be/abc?si=123".into())
        );
        assert_eq!(
            extraer_url_compartida("Una publicación (https://x.com/u/status/123)."),
            Some("https://x.com/u/status/123".into())
        );
        assert_eq!(
            extraer_url_compartida("https://example.com/video_(1)"),
            Some("https://example.com/video_(1)".into())
        );
        assert_eq!(extraer_url_compartida("Texto sin enlace válido"), None);
    }
}
