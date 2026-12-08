#!/usr/bin/env python3
"""Añade la actividad para compartir al APK generado por cargo-apk."""

import os
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ANDROID = "http://schemas.android.com/apk/res/android"
ET.register_namespace("android", ANDROID)


def run(*args):
    subprocess.run([str(arg) for arg in args], check=True)


def tool(directory, name):
    suffix = ".bat" if os.name == "nt" and name in ("d8", "apksigner") else (
        ".exe" if os.name == "nt" else ""
    )
    path = directory / (name + suffix)
    if not path.is_file():
        raise FileNotFoundError(f"No se encontró {path}")
    return path


def main():
    sdk = os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT")
    java = os.environ.get("JAVA_HOME")
    if not sdk or not java:
        raise RuntimeError("Configura ANDROID_HOME o ANDROID_SDK_ROOT y JAVA_HOME.")
    sdk = Path(sdk)
    versions = [
        path for path in (sdk / "build-tools").iterdir()
        if path.is_dir() and len(path.name.split(".")) == 3
        and all(part.isdigit() for part in path.name.split("."))
    ]
    if not versions:
        raise RuntimeError("No se encontraron Android SDK Build Tools.")
    build_tools = max(versions, key=lambda path: tuple(map(int, path.name.split("."))))
    android_jar = sdk / "platforms" / "android-33" / "android.jar"
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
    if sys.argv[1:] not in ([], ["--release"]):
        raise RuntimeError("Uso: package_android_share.py [--release]")
    apk_dir = target / ("release" if sys.argv[1:] else "debug") / "apk"
    apk = apk_dir / "yt_descarga_lib.apk"
    source_manifest = apk_dir / "AndroidManifest.xml"
    keystore = Path.home() / ".android" / "debug.keystore"
    for path in (android_jar, apk, source_manifest, keystore):
        if not path.is_file():
            raise FileNotFoundError(f"No se encontró {path}")

    with tempfile.TemporaryDirectory(prefix="android-share-", dir=target) as temp:
        temp = Path(temp)
        classes = temp / "classes"
        dex = temp / "dex"
        classes.mkdir()
        dex.mkdir()
        java_dir = ROOT / "android/java/com/rodrigo/yt_descarga"
        run(tool(Path(java) / "bin", "javac"), "--release", "8", "-classpath",
            android_jar, "-d", classes, java_dir / "ShareActivity.java", java_dir / "CookieFile.java")
        run(tool(build_tools, "d8"), "--min-api", "21", "--lib", android_jar,
            "--output", dex, *sorted(classes.rglob("*.class")))

        manifest = ET.parse(source_manifest)
        application = manifest.getroot().find("application")
        if application is None:
            raise RuntimeError("El manifiesto generado no contiene application.")
        activity = application.find("activity")
        if activity is None or activity.get(f"{{{ANDROID}}}name") != "android.app.NativeActivity":
            raise RuntimeError("No se encontró la actividad nativa esperada.")
        application.set(f"{{{ANDROID}}}hasCode", "true")
        activity.set(f"{{{ANDROID}}}name", "com.rodrigo.yt_descarga.ShareActivity")
        activity.set(f"{{{ANDROID}}}launchMode", "singleTask")
        activity.set(f"{{{ANDROID}}}exported", "true")
        intent_filter = ET.SubElement(activity, "intent-filter")
        ET.SubElement(intent_filter, "action", {f"{{{ANDROID}}}name": "android.intent.action.SEND"})
        ET.SubElement(intent_filter, "category", {f"{{{ANDROID}}}name": "android.intent.category.DEFAULT"})
        ET.SubElement(intent_filter, "data", {f"{{{ANDROID}}}mimeType": "text/plain"})
        manifest_path = temp / "AndroidManifest.xml"
        manifest.write(manifest_path, encoding="utf-8", xml_declaration=True)

        resources = temp / "resources.apk"
        run(tool(build_tools, "aapt"), "package", "-f", "-F", resources,
            "-M", manifest_path, "-I", android_jar, "-S", ROOT / "res")

        unsigned = temp / "unsigned.apk"
        with zipfile.ZipFile(resources) as res, zipfile.ZipFile(apk) as original, \
                zipfile.ZipFile(unsigned, "w", allowZip64=True) as output:
            for archive, is_original in ((res, False), (original, True)):
                for entry in archive.infolist():
                    name = entry.filename
                    if is_original and (
                        name in ("AndroidManifest.xml", "resources.arsc", "classes.dex")
                        or name.startswith(("res/", "META-INF/"))
                    ):
                        continue
                    with archive.open(entry) as src, output.open(entry, "w") as dst:
                        shutil.copyfileobj(src, dst)
            output.write(dex / "classes.dex", "classes.dex")

        aligned = temp / "aligned.apk"
        signed = temp / "signed.apk"
        run(tool(build_tools, "zipalign"), "-f", "-p", "4", unsigned, aligned)
        run(tool(build_tools, "apksigner"), "sign", "--ks", keystore,
            "--ks-key-alias", "androiddebugkey", "--ks-pass", "pass:android",
            "--key-pass", "pass:android", "--v4-signing-enabled", "false",
            "--out", signed, aligned)
        run(tool(build_tools, "apksigner"), "verify", signed)
        apk.with_name(apk.name + ".idsig").unlink(missing_ok=True)
        os.replace(signed, apk)
    print(f"APK con Compartir: {apk}")


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, subprocess.CalledProcessError, ET.ParseError,
            zipfile.BadZipFile) as error:
        print(f"Error al empaquetar Compartir: {error}", file=sys.stderr)
        sys.exit(1)
