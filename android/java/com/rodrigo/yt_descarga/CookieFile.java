package com.rodrigo.yt_descarga;

import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.CodingErrorAction;
import java.nio.charset.StandardCharsets;
import java.util.Locale;

final class CookieFile {
    static final int MAX_BYTES = 1024 * 1024;

    static final class InvalidFile extends IOException {
        InvalidFile(String message) {
            super(message);
        }
    }

    static byte[] filter(byte[] input) throws IOException {
        if (input.length > MAX_BYTES) {
            throw new InvalidFile("El archivo supera el límite de 1 MB.");
        }
        final String text;
        try {
            text = StandardCharsets.UTF_8.newDecoder()
                    .onMalformedInput(CodingErrorAction.REPORT)
                    .onUnmappableCharacter(CodingErrorAction.REPORT)
                    .decode(ByteBuffer.wrap(input)).toString();
        } catch (CharacterCodingException e) {
            throw new InvalidFile("El archivo no es texto UTF-8 válido.");
        }
        StringBuilder filtered = new StringBuilder("# Netscape HTTP Cookie File\n");
        boolean auth = false;
        boolean csrf = false;
        boolean authWeb = false;
        boolean csrfWeb = false;
        int lineNumber = 0;
        for (String line : text.split("\\r?\\n")) {
            lineNumber++;
            if (line.isEmpty() || (line.startsWith("#") && !line.startsWith("#HttpOnly_"))) {
                continue;
            }
            String[] fields = line.split("\t", -1);
            if (fields.length != 7) {
                throw invalidLine(lineNumber, "se esperaban siete columnas separadas por tabuladores");
            }
            String domain = fields[0].replaceFirst("^#HttpOnly_", "").toLowerCase(Locale.ROOT);
            String host = domain.startsWith(".") ? domain.substring(1) : domain;
            if (!(host.equals("x.com") || host.endsWith(".x.com")
                    || host.equals("twitter.com") || host.endsWith(".twitter.com"))) {
                continue;
            }
            if (!(fields[1].equals("TRUE") || fields[1].equals("FALSE"))) {
                throw invalidLine(lineNumber, "indicador de subdominios no válido");
            }
            if (domain.startsWith(".") != fields[1].equals("TRUE")) {
                throw invalidLine(lineNumber, "el indicador de subdominios no coincide con el dominio");
            }
            if (!(fields[3].equals("TRUE") || fields[3].equals("FALSE"))) {
                throw invalidLine(lineNumber, "indicador de conexión segura no válido");
            }
            if (!fields[2].startsWith("/")) {
                throw invalidLine(lineNumber, "la ruta de la cookie debe comenzar con /");
            }
            if (!fields[4].isEmpty() && !fields[4].matches("[0-9]+(\\.[0-9]+)?")) {
                throw invalidLine(lineNumber, "fecha de expiración no válida");
            }
            final long expiry;
            try {
                int decimalPoint = fields[4].indexOf('.');
                String seconds = decimalPoint < 0 ? fields[4] : fields[4].substring(0, decimalPoint);
                long wholeSeconds = seconds.isEmpty() ? 0 : Long.parseLong(seconds);
                // yt-dlp treats zero as a session cookie, not an expired timestamp.
                boolean fractionalEpoch = decimalPoint >= 0 && wholeSeconds == 0
                        && fields[4].substring(decimalPoint + 1).matches(".*[1-9].*");
                expiry = fractionalEpoch ? 1 : wholeSeconds;
                fields[4] = fractionalEpoch ? "1" : seconds;
            } catch (NumberFormatException e) {
                throw invalidLine(lineNumber, "fecha de expiración fuera de rango");
            }
            for (int i = 0; i < fields.length; i++) {
                if (i > 0) {
                    filtered.append('\t');
                }
                filtered.append(fields[i]);
            }
            filtered.append('\n');
            boolean usable = (expiry == 0 || expiry > System.currentTimeMillis() / 1000)
                    && fields[2].equals("/") && !fields[6].isEmpty();
            if (usable) {
                // La web y la API pueden recibir cookies de distintos dominios.
                // Exigimos las dos credenciales en ambos contextos para rechazar
                // exportaciones parciales antes de reemplazar la sesión anterior.
                boolean appliesToApi = host.equals("api.x.com")
                        || (host.equals("x.com") && fields[1].equals("TRUE"));
                boolean appliesToWeb = host.equals("x.com");
                auth |= appliesToApi && fields[5].equals("auth_token");
                csrf |= appliesToApi && fields[5].equals("ct0");
                authWeb |= appliesToWeb && fields[5].equals("auth_token");
                csrfWeb |= appliesToWeb && fields[5].equals("ct0");
            }
        }
        if (!auth || !csrf || !authWeb || !csrfWeb) {
            throw new InvalidFile("Faltan cookies vigentes de sesión de X; exporta la sesión completa en formato Netscape.");
        }
        return filtered.toString().getBytes(StandardCharsets.UTF_8);
    }

    private static InvalidFile invalidLine(int lineNumber, String reason) {
        return new InvalidFile("Línea " + lineNumber + ": " + reason + ".");
    }

    private CookieFile() {}
}
