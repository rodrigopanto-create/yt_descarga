package com.rodrigo.yt_descarga;

import java.io.IOException;
import java.nio.charset.StandardCharsets;

public class CookieFileTest {
    private static void invalid(String input, String expectedMessage) throws Exception {
        try {
            CookieFile.filter(input.getBytes(StandardCharsets.UTF_8));
            throw new AssertionError("El archivo inválido fue aceptado");
        } catch (CookieFile.InvalidFile expected) {
            if (!expected.getMessage().contains(expectedMessage)
                    || expected.getMessage().contains("fake-")) {
                throw new AssertionError("El diagnóstico es incorrecto o muestra un valor");
            }
        }
    }

    public static void main(String[] args) throws Exception {
        String input = "# Netscape HTTP Cookie File\n"
                + "#HttpOnly_.x.com\tTRUE\t/\tTRUE\t2000000000.75\tauth_token\tfake-auth\n"
                + ".x.com\tTRUE\t/\tTRUE\t2000000000\tct0\tfake-csrf\n"
                + ".other.example\tTRUE\t/\tTRUE\t2000000000\tsession\tfake-other\n"
                + ".x.com.evil.example\tTRUE\t/\tTRUE\t2000000000\tsession\tfake-evil\n";
        String result = new String(CookieFile.filter(input.getBytes(StandardCharsets.UTF_8)),
                StandardCharsets.UTF_8);
        if (!result.contains("#HttpOnly_.x.com") || !result.contains("\tct0\t")
                || !result.contains("\t2000000000\tauth_token\t")
                || result.contains("2000000000.75")
                || result.contains("fake-other") || result.contains("fake-evil")) {
            throw new AssertionError("No se filtraron correctamente los dominios");
        }
        invalid(".x.com\tTRUE\t/\tTRUE\t0\tauth_token\tfake-auth\n", "Faltan cookies");
        invalid(".x.com\tTRUE\t/\tTRUE\t0\tct0\tfake-csrf\n", "Faltan cookies");
        invalid(".x.com\tFALSE\t/\tTRUE\t0\tauth_token\tfake-auth\n"
                + ".x.com\tTRUE\t/\tTRUE\t0\tct0\tfake-csrf\n", "Línea 1: el indicador de subdominios");
        invalid(".x.com\tTRUE\t/\tTRUE\tbad\tauth_token\tfake-auth\n"
                + ".x.com\tTRUE\t/\tTRUE\t0\tct0\tfake-csrf\n", "Línea 1: fecha de expiración");
        invalid(".x.com\tTRUE\t/\tTRUE\t1\tauth_token\tfake-auth\n"
                + ".x.com\tTRUE\t/\tTRUE\t0\tct0\tfake-csrf\n", "Faltan cookies");
        invalid(".x.com\tTRUE\t/\tTRUE\t0.5\tauth_token\tfake-auth\n"
                + ".x.com\tTRUE\t/\tTRUE\t0\tct0\tfake-csrf\n", "Faltan cookies");
        invalid("No es un archivo de cookies", "Línea 1: se esperaban siete columnas");
        try {
            CookieFile.filter(new byte[CookieFile.MAX_BYTES + 1]);
            throw new AssertionError("El archivo demasiado grande fue aceptado");
        } catch (IOException expected) {
        }
        System.out.println("Pruebas de cookies de X correctas.");
    }
}
