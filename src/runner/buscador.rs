use super::{
    finder::preparar_binarios,
    instalador::{ejecutar_con_timeout, MAX_BYTES_SALIDA_PROCESO},
    ytdlp::crear_comando_ytdlp,
};
use std::time::Duration;

const MAX_RESULTADOS: usize = 8;
const MAX_CONSULTA: usize = 200;

#[derive(Debug, PartialEq)]
pub struct ResultadoBusqueda {
    pub titulo: String,
    pub canal: String,
    pub url: String,
}

pub struct Busqueda {
    pub resultados: Vec<ResultadoBusqueda>,
    pub aviso: Option<String>,
}

pub fn buscar(consulta: &str) -> Result<Busqueda, String> {
    let consulta = consulta.trim();
    if consulta.is_empty() || consulta.chars().count() > MAX_CONSULTA {
        return Err(format!(
            "Escribe una búsqueda de 1 a {MAX_CONSULTA} caracteres."
        ));
    }

    let (binarios, aviso) = preparar_binarios()?;
    let mut cmd = crear_comando_ytdlp(&binarios.ytdlp);
    cmd.args([
        "--ignore-config",
        "--flat-playlist",
        "--no-warnings",
        "--print",
        "%(id)j\t%(title)j\t%(channel,uploader)j",
        "--",
    ])
    .arg(format!("ytsearch{MAX_RESULTADOS}:{consulta}"));
    let salida = ejecutar_con_timeout(cmd, Duration::from_secs(90))
        .map_err(|error| format!("No se pudo completar la búsqueda: {error}"))?;
    if !salida.estado.success() {
        let detalle: String = salida.stderr.trim().chars().take(500).collect();
        return Err(if detalle.is_empty() {
            format!("La búsqueda terminó con {}.", salida.estado)
        } else {
            format!("La búsqueda falló: {detalle}")
        });
    }
    if salida.stdout.len() as u64 >= MAX_BYTES_SALIDA_PROCESO {
        return Err("La respuesta de búsqueda excedió el límite permitido.".to_string());
    }
    let resultados = interpretar_resultados(&salida.stdout)?;
    Ok(Busqueda { resultados, aviso })
}

fn interpretar_resultados(salida: &str) -> Result<Vec<ResultadoBusqueda>, String> {
    let mut resultados = Vec::new();
    for linea in salida.lines().filter(|linea| !linea.trim().is_empty()) {
        if resultados.len() == MAX_RESULTADOS {
            return Err("La búsqueda devolvió demasiados resultados.".to_string());
        }
        let campos: Vec<&str> = linea.split('\t').collect();
        if campos.len() != 3 {
            return Err(
                "La respuesta de búsqueda está incompleta o tiene un formato inválido.".to_string(),
            );
        }
        let id: String = serde_json::from_str(campos[0])
            .map_err(|_| "La búsqueda devolvió un identificador inválido.".to_string())?;
        if id.len() != 11
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err("La búsqueda devolvió un identificador de YouTube inválido.".to_string());
        }
        let titulo: String = serde_json::from_str(campos[1])
            .map_err(|_| "La búsqueda devolvió un título inválido.".to_string())?;
        let canal: Option<String> = serde_json::from_str(campos[2])
            .map_err(|_| "La búsqueda devolvió un canal inválido.".to_string())?;
        if titulo.trim().is_empty() {
            return Err("La búsqueda devolvió un título vacío.".to_string());
        }
        resultados.push(ResultadoBusqueda {
            titulo,
            canal: canal
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "Canal desconocido".to_string()),
            url: format!("https://www.youtube.com/watch?v={id}"),
        });
    }
    Ok(resultados)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpreta_datos_json_y_rechaza_respuestas_incompletas() {
        let resultados =
            interpretar_resultados("\"abcdefghijk\"\t\"Título\\tprueba\"\t\"Canal\"\n").unwrap();
        assert_eq!(resultados[0].titulo, "Título\tprueba");
        assert_eq!(
            resultados[0].url,
            "https://www.youtube.com/watch?v=abcdefghijk"
        );
        assert!(interpretar_resultados("\"abcdefghijk\"\t\"truncado").is_err());
        assert!(interpretar_resultados("\"../evil\"\t\"Título\"\t\"Canal\"").is_err());
        assert!(interpretar_resultados("").unwrap().is_empty());
    }
}
