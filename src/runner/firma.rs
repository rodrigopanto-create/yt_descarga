use openpgp::parse::stream::{
    DetachedVerifierBuilder, MessageLayer, MessageStructure, VerificationHelper,
};
use openpgp::parse::Parse;
use openpgp::policy::StandardPolicy;
use openpgp::{Cert, KeyHandle};
use sequoia_openpgp as openpgp;

const KEY: &[u8] = include_bytes!("yt-dlp-public.key");
const FINGERPRINT: &str = "AC0CBBE6848D6A873464AF4E57CF65933B5A7581";

struct TrustedKey(Cert);

impl VerificationHelper for TrustedKey {
    fn get_certs(&mut self, _ids: &[KeyHandle]) -> openpgp::Result<Vec<Cert>> {
        Ok(vec![self.0.clone()])
    }

    fn check(&mut self, structure: MessageStructure<'_>) -> openpgp::Result<()> {
        let valid = structure.into_iter().any(|layer| match layer {
            MessageLayer::SignatureGroup { results } => results.iter().any(Result::is_ok),
            _ => false,
        });
        if valid {
            Ok(())
        } else {
            Err(std::io::Error::other("Firma de yt-dlp ausente o inválida").into())
        }
    }
}

pub(crate) fn verificar(sumas: &[u8], firma: &[u8]) -> Result<(), String> {
    let cert = Cert::from_bytes(KEY).map_err(|e| format!("Clave de yt-dlp inválida: {e}"))?;
    if cert.fingerprint().to_string() != FINGERPRINT {
        return Err("La huella de la clave de yt-dlp no coincide".into());
    }

    let policy = StandardPolicy::new();
    let mut verifier = DetachedVerifierBuilder::from_bytes(firma)
        .and_then(|builder| builder.with_policy(&policy, None, TrustedKey(cert)))
        .map_err(|e| format!("No se pudo preparar la verificación OpenPGP: {e}"))?;
    verifier
        .verify_bytes(sumas)
        .map_err(|e| format!("Firma de sumas yt-dlp inválida: {e}"))
}

#[cfg(test)]
mod tests {
    use super::verificar;

    const SUMAS: &[u8] = include_bytes!("../../tests/fixtures/SHA2-256SUMS");
    const FIRMA: &[u8] = include_bytes!("../../tests/fixtures/SHA2-256SUMS.sig");

    #[test]
    fn acepta_firma_oficial() {
        verificar(SUMAS, FIRMA).expect("la firma oficial debe ser válida");
    }

    #[test]
    fn rechaza_sumas_alteradas() {
        let mut sumas = SUMAS.to_vec();
        sumas[0] ^= 1;
        assert!(verificar(&sumas, FIRMA).is_err());
    }

    #[test]
    fn rechaza_firma_alterada() {
        let mut firma = FIRMA.to_vec();
        let last = firma.len() - 1;
        firma[last] ^= 1;
        assert!(verificar(SUMAS, &firma).is_err());
    }

    #[test]
    fn rechaza_firma_ausente() {
        assert!(verificar(SUMAS, &[]).is_err());
    }
}
