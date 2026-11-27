# Documentación de yt_descarga

## Descripción general

`yt_descarga` es un proyecto educativo desarrollado en Rust para solicitar contenido de
YouTube, X y otros sitios compatibles con yt-dlp en formatos de audio y video. La
disponibilidad depende del sitio y de los permisos de la cuenta. Está pensado para:

- escritorio (Windows, Linux, macOS)
- Android
- web local con servidor Actix y cliente WASM

La lógica de descarga se apoya en `yt-dlp` y, cuando está disponible, `ffmpeg` para tareas de extracción y conversión.

## Arquitectura

### 1. Interfaz gráfica

La UI principal vive en `src/app.rs` y se basa en `eframe` / `egui`. Permite:

- introducir una URL
- iniciar descarga como MP3 o MP4
- observar logs en tiempo real
- ver el progreso de la transferencia actual y detener una descarga nativa
- recibir enlaces mediante Compartir y acceder al portapapeles en Android
- importar o borrar opcionalmente una sesión de X en Android
- mostrar una pantalla inicial mientras se preparan las herramientas nativas

### 2. Módulo de descarga

`src/downloader.rs` centraliza la ejecución de procesos externos. Maneja dos caminos:

- nativo: utiliza `std::process::Command`
- web/WASM: envía la petición al backend Actix

### 3. Runner de binarios

`src/runner/` encapsula la construcción de los comandos y la resolución de rutas:

- `finder.rs`: resolución y validación de `yt-dlp`/`ffmpeg`.
  - Escritorio: valida los candidatos de `PATH`, `%LOCALAPPDATA%/yt_descarga/bin` (o equivalente) y `bin/`, y elige la versión más reciente. Si no hay candidato válido, usa descarga de respaldo (`descargar_fallback_github`) al directorio gestionado.
  - Android: prepara CPython PIE Bionic desde `nativeLibraryDir/libpython3.so`, verifica el manifiesto SHA-256 y extrae el zipapp/runtime a `files/python-runtime/<version>` mediante staging en `files/tmp`. Genera `files/bin/yt-dlp`, un wrapper ejecutado por `/system/bin/sh`. No trata `libytdlp.so` como CLI.
- `instalador.rs`: descarga e instalación segura desde GitHub Releases:
  1. Obtiene la etiqueta de `releases/latest`.
  2. Comprueba el SHA-256 contra `SHA2-256SUMS` de esa misma release.
  3. Descarga por streaming a un temporal en el directorio de destino, con límites de tamaño.
  4. Valida la cabecera PE/ELF/Mach-O y la arquitectura.
  5. Ejecuta `--version` con un timeout de 120 s.
  6. Instala con `rename` sobre el destino, sin borrar antes la versión anterior.
  7. Ante cualquier fallo, elimina el temporal y conserva el binario previo.
  - Limitación: no se verifica la firma GPG (`SHA2-256SUMS.sig`). Por eso el hash detecta corrupción, truncado y mezclas entre releases, pero no protege frente a una release comprometida en origen.
- `ytdlp.rs`: argumentos para `yt-dlp`
- `ffmpeg.rs`: inyección de la ruta de ffmpeg

La preparación validada se reutiliza en el proceso. Se consulta la release estable al
iniciar la interfaz nativa y antes de cada descarga; si hay una versión más reciente,
se instala en almacenamiento gestionado por la aplicación, no sobre un binario del
sistema. En Android se verifica y activa un zipapp privado separado, sin alterar el
runtime incluido en el APK. Ante un fallo de consulta o actualización se muestra una
advertencia y se usa la última versión válida disponible. Si ninguna herramienta puede
prepararse, se muestra un error. El backend realiza su propia preparación al descargar;
GitHub Pages no ejecuta el backend.

### 4. Entrada de la app

- `src/lib.rs`: exports para la librería y puntos de entrada para Android y WebAssembly
- `src/main.rs`: ejecutable de escritorio y backend web local

## Requisitos

### Escritorio

- Rust / Cargo instalado
- `yt-dlp` válido en `PATH`, en el directorio gestionado o en `bin/`; si falta, se intenta descargar y verificar automáticamente (Windows x86/x64/ARM64, macOS, Linux x86_64/aarch64)
- `ffmpeg` disponible en el sistema o como ejecutable acompañante si se necesita extraer audio o combinar pistas

### Android

- CPython PIE compilado con NDK para Bionic/AArch64 en `jniLibs/arm64-v8a/libpython3.so`
- zipapp y manifiesto con hashes en `assets/android-runtime/`; el formato completo se documenta en [`assets/README.md`](./assets/README.md)
- La primera instalación valida cada hash y la versión CPython/yt-dlp antes de activar el runtime versionado. Los archivos de `files/` no se ejecutan directamente: el wrapper usa `/system/bin/sh` para respetar W^X.
- ffmpeg es opcional; solo se usa si se declara su hash y pasa validación ELF, arquitectura y `-version`.
- Los artefactos actuales `assets/yt-dlp.bin` y `jniLibs/arm64-v8a/libytdlp.so` no son compatibles por defecto. Si falta el nuevo runtime, el resolvedor devuelve un error claro.

### WebAssembly

- se requiere `wasm-pack` para compilar el frontend
- el backend nativo sigue sirviendo la interfaz y la API local
- el servidor local escucha en el puerto `8082`
- la interfaz es instalable como PWA en localhost o HTTPS y cachea el shell web; las descargas necesitan conexión con el backend

## Flujo de descarga

1. El usuario introduce la URL.
2. La app valida que no esté vacía.
3. Se reutilizan las herramientas preparadas y se consulta si hay una actualización.
4. Se arma el comando de `yt-dlp` con formato MP3 o MP4.
5. El proceso se ejecuta en un hilo secundario.
6. La salida se reenvía a la UI.
7. En Android 10 o posterior, cada archivo terminado se publica individualmente en
   `Download/yt_descarga`, incluso durante una playlist.
8. La aplicación detecta el fin de la descarga y vuelve a habilitar los botones.

## Videos de X sin cookies

Sin una sesión facilitada por la aplicación, yt-dlp puede descargar algunos videos públicos
de X, pero otros pueden no estar disponibles, por ejemplo, publicaciones restringidas por
edad o cuenta. En una prueba anterior una publicación restringida falló sin sesión; el
usuario confirmó que se descargó tras importar cookies. El mensaje de video no accesible
también puede indicar contenido eliminado, privado, limitado por región o cambios en X;
no demuestra por sí mismo cuál es la causa. No implica la eliminación de archivos que ya
se hubieran publicado.

La app Android ofrece una importación **opcional** de cookies Netscape de una sesión
autorizada, pero no inicia sesión automáticamente ni lee la sesión de la app de X o del
navegador. Las cookies se filtran para X/Twitter, se almacenan en una carpeta privada
excluida de respaldos y solo se adjuntan a enlaces HTTPS de esos dominios. La importación
sin exportar cookies no está implementada, y una sesión no permite acceder a contenido
que la cuenta no esté autorizada a ver. No compartir cookies ni sus valores; borrar tanto
la sesión importada con el botón correspondiente como la copia exportada cuando ya no
se necesiten.

Las instrucciones de uso y diagnóstico están en [README.md](README.md#videos-de-x-y-sesiones);
el flujo técnico de importación está en [src/README.md](src/README.md#x-sesión-privacidad-y-fallo-sin-cookies).

## Directorio esperado

```text
yt_descarga/
├── bin/
│   ├── yt-dlp
│   ├── yt-dlp.exe
│   ├── ffmpeg
│   └── ffmpeg.exe
├── src/
├── Cargo.toml
├── README.md
├── DOCUMENTACION.md
├── src/README.md
└── web/
```

## Consideraciones de uso

- En escritorio, si falta `yt-dlp`, se descarga de GitHub Releases y solo se instala si pasa todas las verificaciones. `ffmpeg` debe colocarse a mano.
- En Android, los binarios deben ir empaquetados en `jniLibs`.
- Si `ffmpeg` no existe, la descarga puede seguir funcionando para ciertos flujos, pero no siempre será posible convertir o combinar streams.

## Siguientes mejoras sugeridas

- mejor manejo de errores de red o de YouTube
- progreso agregado de playlists y conversiones, además de la transferencia actual
- validación de URLs antes de iniciar la descarga
- soporte más sólido para conversiones y rutas personalizadas
- alternativas autorizadas de inicio de sesión que no requieran exportar cookies
