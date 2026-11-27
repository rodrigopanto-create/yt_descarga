# Documentación interna del proyecto

Esta carpeta contiene la lógica principal del cliente y de la descarga. El flujo principal se compone de una interfaz en `egui`, un conjunto de comandos para `yt-dlp` y una capa de resolución de binarios que adapta el comportamiento según la plataforma.

## Módulos principales

### `app.rs`

Define la UI del usuario y gestiona el estado de la aplicación:

- entrada de URL
- botón para descargar MP3 o MP4
- botón para detener yt-dlp y sus procesos auxiliares en la app nativa
- estado de descarga activo/inactivo
- progreso de la transferencia actual y actividad durante preparación o conversión
- consola de mensajes legibles en pantalla, conservando detalles de errores
- acceso al portapapeles en Android
- recepción de enlaces de texto desde Compartir en Android; el usuario elige MP3 o MP4
- importación opcional y eliminación de cookies de X desde un archivo Netscape en Android
- estética de terminal oscura con texto monoespaciado, compartida entre plataformas
- pantalla de inicio nativa mientras se preparan las herramientas y se busca una actualización

El icono de la PWA se reutiliza en la ventana de escritorio y en el lanzador
Android. El recurso Android en `android/res/mipmap-nodpi/ic_launcher.png` es
una copia de `icons/icon-512.png`; al actualizar el icono, actualizar ambos.

La actividad Android para recibir enlaces usa `android/java/.../ShareActivity.java`.
`scripts/package_android_share.py` compila e incorpora su DEX y el filtro
`ACTION_SEND` al APK de depuración después de `cargo apk build`. El script de
compilación Android de PowerShell ejecuta este paso automáticamente. Un APK
construido solo con `cargo apk build` no incluye la función Compartir.

#### X: sesión, privacidad y fallo sin cookies

Sin una sesión suministrada a yt-dlp, algunas publicaciones públicas de X pueden
funcionar, pero las restringidas pueden no devolver un video accesible. Esto se observó
con una publicación restringida; posteriormente el usuario confirmó que pudo descargarla
al importar cookies. El fallo no implica que todos los videos de X necesiten cookies ni
que se haya borrado un archivo previamente descargado.

La app no extrae la sesión de la aplicación de X ni del navegador. La interfaz Android
ofrece **IMPORTAR SESIÓN X** como alternativa: el selector abre un archivo local Netscape
en UTF-8 de hasta 1 MiB. `CookieFile.filter` comprueba siete columnas separadas por
tabuladores, indicadores, rutas y expiraciones; conserva únicamente dominios de X/Twitter
y exige cookies `auth_token` y `ct0` utilizables tanto para la web de X como para su API.
El nombre de estas cookies es información técnica; sus **valores son secretos**.
Un archivo incompleto, caducado o mal formado se rechaza con un error visible.

`ShareActivity` guarda el resultado en `getNoBackupFilesDir()/x-cookies.txt`, usando un
temporal y renombrado para no reemplazar la sesión anterior antes de validar la nueva.
La UI obtiene la ruta mediante JNI y la pasa a `ejecutar_descarga_controlada`. En
`ytdlp::agregar_cookies_x`, se añade `--cookies` solo si existe una ruta y la URL
analizada usa HTTPS con host `x.com`, `twitter.com` o un subdominio real de estos.
No se envían las cookies importadas a otros sitios ni a URLs HTTP.

**BORRAR SESIÓN X** elimina el archivo guardado por la app. No elimina automáticamente
la exportación original: el usuario debe borrarla aparte. Nunca registrar, publicar o
adjuntar valores de cookies a diagnósticos; deben tratarse como credenciales.
La validación de formato no verifica que la sesión siga aceptada por X ni concede
acceso a contenido privado, eliminado o restringido para esa cuenta.

El mensaje «X no devolvió un video accesible» conserva el detalle original de yt-dlp y
es una indicación, no un diagnóstico definitivo: pueden intervenir sesión, disponibilidad,
región o cambios en el extractor. En escritorio y en el backend la UI no importa la
sesión Android; una diferencia con la terminal de una PC puede deberse a versión,
configuración, sesión u otras condiciones del servicio.

El caso de WASM usa un canal `mpsc` para devolver mensajes desde el backend al frontend, mientras que el caso nativo ejecuta el proceso directamente en un hilo.

### `downloader.rs`

Es el punto central de la descarga:

- prepara el comando según el tipo de archivo
- ejecuta el proceso en un hilo separado
- recolecta stdout/stderr y los reenvía a la UI
- envía el código `__FIN__` para indicar el final del proceso

La implementación difiere entre:

- `not(target_arch = "wasm32")`: proceso nativo usando `std::process::Command`
- `target_arch = "wasm32"`: solicitud HTTP a la API del backend local

En la app nativa, detener durante la preparación espera a que termine esa fase y evita
iniciar yt-dlp. Los archivos ya publicados se conservan; los parciales permanecen para
recuperación. La interfaz web no ofrece detener el proceso remoto con la API actual.
La preparación se realiza en un hilo, sin esperar artificialmente, y su resultado se
reutiliza durante el proceso. Se consulta la última release estable al iniciar y antes de
cada descarga nativa; si falla la consulta o instalación se avisa y se conserva la última
versión válida disponible. Si ninguna herramienta puede prepararse, la interfaz muestra
el error y vuelve a intentar al iniciar una descarga. La pantalla web no prepara herramientas
locales; su backend realiza la comprobación al recibir una descarga.

### `runner/`

Contiene la lógica de construcción de comandos y resolución de ejecutables.

#### `finder.rs`

Resuelve la ruta de `yt-dlp` y, si existe, de `ffmpeg`:

- escritorio: `PATH`, directorio gestionado por la app y `bin/` local; se valida cada candidato y se usa la versión más reciente. Las actualizaciones se instalan en la carpeta privada, sin modificar el ejecutable del sistema
- Android: `android_yt_dlp::prepare_android_tools`, que valida CPython PIE Bionic, el zipapp y los hashes del manifiesto; genera el wrapper en `files/bin/yt-dlp`
- WASM: usa un valor ficticio porque no se ejecuta dentro del navegador

#### `android_yt_dlp.rs`

Prepara el runtime CPython + yt-dlp zipapp descrito en `assets/README.md`. El ejecutable Python
debe venir en `jniLibs/arm64-v8a/libpython3.so`; el intérprete y ffmpeg se validan como ELF PIE
AArch64 con cargador Bionic antes de ejecutarlos. El zipapp y los archivos Python se extraen por
streaming, se verifican mediante SHA-256 y se activan en una carpeta versionada.
Las actualizaciones del zipapp se descargan por separado y se comprueban con
`SHA2-256SUMS` de la misma release y con `--version` antes de activarlas atómicamente.
El zipapp incluido en el APK no se modifica y sirve de respaldo. En el siguiente inicio
se comprueba de nuevo el hash guardado de las actualizaciones privadas. Como en el
instalador de escritorio, el checksum se obtiene por HTTPS de GitHub, pero no se verifica
la firma GPG: no protege frente a una release comprometida en origen.

#### `ytdlp.rs`

Construye los comandos de `yt-dlp` con opciones de:

- extracción de audio `-x --audio-format mp3`
- soporte para playlists
- aviso de cada archivo completado para publicarlo inmediatamente en Android
- nombres restringidos
- cliente Android del extractor de YouTube
- salida en la carpeta de descargas

#### `ffmpeg.rs`

Añade la ubicación de `ffmpeg` a la línea de comandos cuando se dispone del ejecutable.

### `lib.rs`

Define las entradas de la librería:

- `YtApp` visible para el ejecutable principal
- código específico para Android (`android_main`)
- punto de arranque de WASM para `eframe`

### `main.rs`

Es el ejecutable de escritorio y también el backend local:

- inicia el servidor Actix en el puerto 8082
- expone la ruta `/api/status`
- expone la ruta `/api/download`
- sirve la interfaz estática desde `./web` o `index.html`
- sirve `manifest.webmanifest`, `sw.js` y el icono PWA desde la raíz del proyecto

## Flujo de descarga

1. El usuario introduce una URL y pulsa MP3 o MP4.
2. La UI llama a `ejecutar_descarga` desde `downloader.rs`.
3. El módulo `runner` resuelve y valida `yt-dlp` y `ffmpeg` (Android prepara el wrapper Python).
4. Se construye el comando con `YtDlpCommand`.
5. El proceso se lanza en hilo separado.
6. Los logs se transmiten al cliente mediante `Sender<String>`.
7. El porcentaje corresponde a la transferencia actual, no al total de una playlist
   ni a la conversión; si no se conoce el tamaño, se muestra actividad.
8. Cuando termina, la UI reanuda el estado de la aplicación.

## Recomendaciones de desarrollo

- Mantener la salida de logs útil y legible para depuración.
- No asumir que `ffmpeg` siempre existe; manejar la ausencia de forma controlada.
- Probar la descarga en escritorio y Android por separado.
- Evitar cambiar la estructura de `runner` sin revisar los comandos construidos.
- Mantener la documentación sincronizada con la implementación real del proyecto.

## Ejemplo de comando generado

```bash
bin/yt-dlp -x --audio-format mp3 --yes-playlist --no-warnings --restrict-filenames --newline --no-quiet --progress --progress-template "download:__YT_DESCARGA_PROGRESS__%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes,progress.total_bytes_estimate)s" --print "after_move:__YT_DESCARGA_FILE__%(filepath)s" --extractor-args youtube:player_client=android -f ba/b -o "C:/Users/Usuario/Downloads/%(title)s.%(ext)s" "https://youtube.com/playlist?list=..."
```