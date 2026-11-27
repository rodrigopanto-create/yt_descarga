package com.rodrigo.yt_descarga;

import android.app.NativeActivity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayDeque;

public class ShareActivity extends NativeActivity {
    private final ArrayDeque<String> sharedTexts = new ArrayDeque<>();
    private final ArrayDeque<String> cookieMessages = new ArrayDeque<>();
    private static final int PICK_X_COOKIES = 103;
    private boolean importingCookies;

    @Override
    protected void onCreate(Bundle state) {
        if (state == null) {
            receiveShare(getIntent());
        }
        super.onCreate(state);
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        receiveShare(intent);
    }

    private synchronized void receiveShare(Intent intent) {
        if (intent != null && Intent.ACTION_SEND.equals(intent.getAction())) {
            CharSequence text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT);
            if (text != null) {
                sharedTexts.addLast(text.toString());
            }
        }
    }

    public synchronized String takeSharedText() {
        return sharedTexts.pollFirst();
    }

    public synchronized String takeCookieMessage() {
        return cookieMessages.pollFirst();
    }

    public synchronized String cookieImportState() {
        return importingCookies ? "importando" : "listo";
    }

    private File cookieFile() {
        return new File(getNoBackupFilesDir(), "x-cookies.txt");
    }

    public synchronized String getXCookiesPath() {
        File file = cookieFile();
        return file.isFile() ? file.getAbsolutePath() : null;
    }

    public synchronized void deleteXCookies() throws IOException {
        if (importingCookies) {
            throw new IOException("Espera a que termine la importación.");
        }
        File file = cookieFile();
        if (file.exists() && !file.delete()) {
            throw new IOException("No se pudieron eliminar las cookies de X.");
        }
    }

    public synchronized void chooseXCookies() {
        if (importingCookies) {
            return;
        }
        importingCookies = true;
        runOnUiThread(() -> {
            try {
                Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                intent.setType("*/*");
                startActivityForResult(intent, PICK_X_COOKIES);
            } catch (RuntimeException error) {
                finishCookieImport("No se pudo abrir el selector de archivos de Android.");
            }
        });
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode != PICK_X_COOKIES) {
            return;
        }
        if (resultCode != RESULT_OK || data == null || data.getData() == null) {
            finishCookieImport("Importación de cookies cancelada.");
            return;
        }
        Uri uri = data.getData();
        synchronized (this) {
            importingCookies = true;
        }
        new Thread(() -> importCookies(uri)).start();
    }

    private void importCookies(Uri uri) {
        File temp = null;
        try (InputStream input = getContentResolver().openInputStream(uri)) {
            if (input == null) {
                throw new IOException("No se pudo abrir el archivo seleccionado.");
            }
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            byte[] buffer = new byte[8192];
            int count;
            while ((count = input.read(buffer)) != -1) {
                if (bytes.size() + count > CookieFile.MAX_BYTES) {
                    throw new CookieFile.InvalidFile("El archivo supera el límite de 1 MB.");
                }
                bytes.write(buffer, 0, count);
            }
            byte[] filtered = CookieFile.filter(bytes.toByteArray());
            temp = File.createTempFile("x-cookies-", ".tmp", getNoBackupFilesDir());
            try (FileOutputStream output = new FileOutputStream(temp)) {
                output.write(filtered);
                output.getFD().sync();
            }
            if (!temp.renameTo(cookieFile())) {
                throw new IOException("No se pudieron guardar las cookies de X.");
            }
            temp = null;
            finishCookieImport("Sesión de X importada. Se usará solo para enlaces de X.");
        } catch (CookieFile.InvalidFile error) {
            finishCookieImport("Error al importar cookies de X: " + error.getMessage());
        } catch (IOException | SecurityException error) {
            finishCookieImport("No se pudieron leer o guardar las cookies de X ("
                    + error.getClass().getSimpleName() + ").");
        } finally {
            if (temp != null && !temp.delete()) {
                android.util.Log.e("YT_DESCARGA", "No se pudo eliminar el archivo temporal de cookies.");
            }
        }
    }

    private synchronized void finishCookieImport(String message) {
        importingCookies = false;
        cookieMessages.addLast(message);
    }
}
