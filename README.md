# YouTube Downloader Portable

Proyecto educativo multiplataforma en Rust para estudiar cómo integrar `yt-dlp` y `ffmpeg`
con una interfaz `eframe` / `egui`. Permite solicitar audio o video de YouTube, X y otros
sitios compatibles con yt-dlp. La disponibilidad depende del sitio, el contenido y la cuenta.
La interfaz recibe mensajes de los hilos de trabajo mediante canales MPSC. El backend Actix
permite utilizar el cliente WASM desde un navegador.

La interfaz nativa usa una estética retro cyberpunk, con una consola que distingue errores,
avisos y archivos completados. Un splash animado prepara las herramientas al iniciar para
reutilizarlas al descargar, en lugar de esperar a esa preparación después de solicitar un archivo.

Usa la aplicación únicamente con contenido que tengas permiso para descargar y respeta las
condiciones del servicio y los derechos de sus autores.

## Uso de la aplicación nativa

1. Al abrir la app aparece una pantalla de inicio mientras se preparan las herramientas y
   se busca una actualización estable de yt-dlp. Esta preparación se ejecuta en segundo
   plano; el resultado se reutiliza durante la ejecución de la aplicación.
2. Pega un enlace o, en Android, compártelo desde otra aplicación hacia **YT Descarga**.
   Después elige **MP3** para audio o **MP4** para video.
3. El panel de estado muestra la etapa activa; la barra indica el avance de la transferencia
   actual o se anima mientras yt-dlp calcula el progreso. No representa el porcentaje total
   de una playlist ni de una conversión. La consola conserva las etapas y presenta los
   mensajes de yt-dlp en un formato más legible.
4. **DETENER PROCESO** solicita cancelar la descarga y sus procesos auxiliares. Si las
   herramientas aún se están preparando, la cancelación queda pendiente hasta que termine esa fase.

En Android 10 o posterior los archivos terminados se publican en `Download/yt_descarga`.
En una playlist se publica cada archivo cuando termina, sin esperar al resto. Los archivos
ya publicados se conservan si después ocurre un error o se detiene el proceso; pueden
quedar archivos temporales para recuperación. En Android 7–9 la preparación del runtime
es posible, pero la publicación en Descargas todavía no está implementada.

### Actualizaciones de yt-dlp

La app busca la última release estable al iniciar y antes de cada descarga nativa. Si existe
una versión más reciente, intenta descargarla y verificarla; no ejecuta `yt-dlp -U` sobre el
binario del sistema. En Android mantiene intacto el zipapp incluido en el APK y activa una
copia privada por separado. Si falla la búsqueda o actualización, muestra una advertencia y
utiliza la última versión válida disponible. Si ninguna herramienta puede prepararse, muestra
un error y permite reintentar al solicitar una descarga.

La comprobación SHA-256 usa el archivo de sumas de la misma release obtenido por HTTPS y
detecta corrupción o mezclas de archivos. **No se verifica la firma GPG de la release**, por
lo que no protege frente a una release comprometida en origen. Actualizar yt-dlp tampoco
garantiza acceso a un contenido restringido.

## Videos de X y sesiones

### Limitación sin cookies

La aplicación no inicia sesión automáticamente en X ni comparte la sesión de la app de X
o del navegador del teléfono. Algunos videos públicos pueden descargarse sin cookies, pero
otros, incluidos algunos contenidos con restricciones de edad o de cuenta, pueden requerir
una sesión autorizada. En pruebas anteriores, una publicación restringida no fue accesible
sin sesión; el usuario confirmó que pudo descargarla tras importar cookies. Esto no demuestra
que todos los videos públicos o restringidos se comporten igual.

Cuando X no entrega un video accesible, la consola puede mostrar: **«X no devolvió un video
accesible. Puede requerir sesión o no estar disponible»**, junto con el detalle de yt-dlp.
Ese mensaje no prueba por sí solo que falten cookies: la publicación también puede haberse
eliminado, ser privada, estar limitada por región o cuenta, o haber cambiado el servicio.
El fallo de extracción no implica que la app haya borrado videos ya descargados.

### Alternativa disponible en Android

1. Comprueba en tu navegador, con una cuenta autorizada, que puedes ver la publicación.
2. Si el video requiere sesión, exporta **localmente** las cookies de esa sesión como archivo
   de texto Netscape y pulsa **IMPORTAR SESIÓN X** en la app. El formato debe ser UTF-8 y
   contener las cookies vigentes de la sesión; si el archivo no es válido, la app informa
   el motivo. La importación sin exportar cookies todavía no está implementada.
3. Comparte o pega el enlace HTTPS de X y vuelve a intentar. Las cookies importadas se usan
   solo para enlaces HTTPS de `x.com`, `twitter.com` y sus subdominios.
4. Para retirarlas de la app, pulsa **BORRAR SESIÓN X**. Si la sesión caduca o se revoca,
   vuelve a autenticarte y, si decides seguir usando esta opción, importa una exportación nueva.

**Las cookies son credenciales:** quien las obtenga podría acceder a tu cuenta. No compartas
el archivo, su contenido ni valores en capturas, logs o incidencias; no lo subas al repositorio.
La app conserva únicamente las cookies de dominios X/Twitter en almacenamiento privado
excluido de las copias de seguridad de Android. Después de importarlas, elimina también la
copia exportada de cualquier dispositivo donde la hayas guardado. Importarlas no concede
acceso a contenido que la cuenta no esté autorizada a ver.

En escritorio y en el backend web, la interfaz no ofrece este botón de importación. Una
instalación de yt-dlp en la PC puede comportarse de forma distinta por su versión,
configuración o sesión: que un comando funcione allí no implica que Android disponga de la
misma sesión. No se ha implementado una sincronización automática entre ambos entornos.

## GitHub Pages / PWA

La interfaz se publica en https://rodrigopanto-create.github.io/yt_descarga/ mediante
[GitHub Actions](.github/workflows/pages.yml).

**GitHub Pages solo aloja la interfaz estática. No ejecuta Rust, yt-dlp ni ffmpeg.**
La publicación es una demostración instalable; las descargas se bloquean con un mensaje
explícito. Para descargar, usa la aplicación nativa o el servidor local.

El workflow compila el cliente WASM desde el código Rust, prepara un directorio que solo
contiene recursos públicos y lo despliega con `actions/deploy-pages`. No publica el repositorio
completo, binarios nativos, assets Android ni credenciales.

En **Settings > Pages > Build and deployment**, seleccionar **GitHub Actions** como origen.
Cada push a `main` despliega automáticamente; también puede iniciarse desde **Actions >
Deploy PWA to GitHub Pages > Run workflow**.

El manifiesto, iconos y service worker usan rutas relativas para funcionar tanto en
`/yt_descarga/` como en la raíz del servidor local. Después de la primera carga correcta, los
recursos de interfaz quedan disponibles sin conexión. Las peticiones de API no se cachean ni
se reproducen. Para actualizar el contenido cacheado al modificar los recursos web, incrementar
la versión de caché en `sw.js`.

## Validación automática

El workflow [Rust CI](.github/workflows/ci.yml) se ejecuta en los pull requests hacia
`main`, en cada push a `main` y manualmente desde Actions. Comprueba el formato con
`cargo fmt --check`, la compilación y las pruebas en Windows con `--locked`, y la
compilación del cliente WASM. El checkout de Windows conserva los bytes de los assets
para que las pruebas del manifiesto Android verifiquen sus hashes sin conversiones CRLF.
`.gitattributes` desactiva la normalización de texto del runtime Android: sus archivos
deben conservar exactamente los bytes cubiertos por el manifiesto, incluidos sus
finales de línea originales.

Estos checks no compilan el APK ni sustituyen las pruebas en dispositivo Android.
La compilación de FFmpeg y el despliegue de Pages conservan sus workflows separados.
Para exigir los resultados antes de fusionar, configurar los tres jobs de Rust CI
como checks requeridos en las reglas de protección de `main`.

## Ejecución local

Instala Rust y, para generar la interfaz web, `wasm-pack`:

```sh
wasm-pack build --target web --out-dir web
cargo run
```

Abre http://127.0.0.1:8082. El backend debe permanecer activo para descargar; los archivos se
guardan en el equipo donde corre el servidor. El servidor también escucha en la red local.
La instalación PWA requiere localhost o HTTPS; una dirección LAN HTTP no ofrece el mismo soporte.

## Modos y dependencias

- **Escritorio:** se buscan candidatos compatibles de yt-dlp en el sistema, el directorio
  gestionado de la app y `bin/`. Si no hay ninguno válido, se intenta instalar una release
  verificada en el directorio gestionado. `ffmpeg` es necesario para algunas conversiones
  y combinaciones de pistas; en Windows los ejecutables usan extensión `.exe`.
- **Android:** usa CPython compilado para Bionic y un zipapp de yt-dlp; un ejecutable Linux
  convencional no es compatible por el solo hecho de tener la misma arquitectura. La
  integración se ha probado en un dispositivo ARM64 con Android 12, pero no garantiza el
  funcionamiento en todos los dispositivos o sitios. Consulta [assets/README.md](assets/README.md)
  para dependencias, compilación del APK y limitaciones.
- Las features `lite` y `full-binaries` están declaradas en `Cargo.toml`; actualmente no
  hay lógica que empaquete automáticamente ejecutables al habilitar `full-binaries`.

## Estructura

- `src/app.rs`: interfaz egui.
- `src/downloader.rs`: descarga nativa y llamadas al backend desde WASM.
- `src/main.rs`: ejecutable de escritorio y servidor Actix.
- `src/lib.rs`: entradas de Android y WASM.
- `src/runner/`: resolución de herramientas y construcción de comandos.
- `index.html`, `manifest.webmanifest`, `sw.js`, `icons/`: shell PWA.
- `web/`: salida de compilación de wasm-pack.

Consulta también [DOCUMENTACION.md](DOCUMENTACION.md) y [src/README.md](src/README.md).
