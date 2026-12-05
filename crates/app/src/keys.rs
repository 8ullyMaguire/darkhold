use std::path::PathBuf;

/// Load the ActivityPub public key.
///
/// Reads from `~/.config/darkhold/federation.pub` at runtime, falling back to
/// the bundled key if the file is missing. The private key (needed for signing
/// outgoing activities) is read from `~/.config/darkhold/federation.pem` by
/// the HTTP layer when signing requests.
pub fn load_public_key_pem() -> String {
    if let Ok(pem) = std::fs::read_to_string(public_key_path()) {
        return pem;
    }
    // Fallback: bundled public key.
    include_str!("federation.pub").to_string()
}

/// Path to the instance's federation public key.
pub fn public_key_path() -> PathBuf {
    config_dir().join("federation.pub")
}

/// Path to the instance's federation private key.
pub fn private_key_path() -> PathBuf {
    config_dir().join("federation.pem")
}

/// The private key outbound requests are signed with, created on first use.
///
/// `generate_keypair()` is called at startup; this is the accessor delivery uses, and it is the same function
/// so a worker started before the startup call cannot sign with a key the actor document does not serve.
pub fn signing_key() -> anyhow::Result<rsa::RsaPrivateKey> {
    generate_keypair_in(&config_dir())
}

fn config_dir() -> PathBuf {
    // An override so two instances on one host — the federation lab, a staging pair — can hold two
    // identities. Without it both would sign with the same private key, which makes a "test between
    // instances" pass while proving only that one instance can talk to itself.
    if let Ok(dir) = std::env::var("DARKHOLD_KEY_DIR") {
        return PathBuf::from(dir);
    }
    std::env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/home/alvaro/"))
        .join(".config/darkhold")
}

/// Generate a fresh RSA keypair into the config directory.
///
/// Called at startup (`AppState::new`) and by `darkhold generate-federation-key`: an instance whose
/// key is missing cannot sign anything, and an actor document that serves a key nobody holds is a
/// claim, not a key. Idempotent: does nothing if a key already exists.
pub fn generate_keypair() -> anyhow::Result<()> {
    let dir = config_dir();
    generate_keypair_in(&dir)?;
    Ok(())
}

/// The keypair, generating it into `dir` if absent. Split from [`generate_keypair`] so a test can
/// point at a scratch directory instead of the process's real home.
pub fn generate_keypair_in(dir: &std::path::Path) -> anyhow::Result<rsa::RsaPrivateKey> {
    use rsa::pkcs8::{DecodePrivateKey, EncodePrivateKey, LineEnding};
    let priv_path = dir.join("federation.pem");
    if let Ok(pem) = std::fs::read_to_string(&priv_path) {
        return Ok(rsa::RsaPrivateKey::from_pkcs8_pem(&pem)?);
    }
    std::fs::create_dir_all(dir)?;
    let key = rsa::RsaPrivateKey::new(&mut rand::thread_rng(), 2048)?;
    std::fs::write(&priv_path, key.to_pkcs8_pem(LineEnding::LF)?.as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&priv_path, std::fs::Permissions::from_mode(0o600))?;
    }
    let public = rsa::pkcs8::EncodePublicKey::to_public_key_pem(&key.to_public_key(), LineEnding::LF)?;
    std::fs::write(dir.join("federation.pub"), public)?;
    tracing::info!(path = %priv_path.display(), "generated ActivityPub RSA keypair");
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keypair_is_created_once_and_reloaded() {
        let dir = std::env::temp_dir().join(format!("darkhold-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let first = generate_keypair_in(&dir).expect("generate");
        let second = generate_keypair_in(&dir).expect("reload");
        assert_eq!(first, second, "the second call must reuse the file");
        let private = dir.join("federation.pem");
        let public = dir.join("federation.pub");
        assert!(private.exists() && public.exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&private).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "the private half must not be world-readable");
        }
        let pem = std::fs::read_to_string(&public).unwrap();
        assert!(pem.contains("BEGIN PUBLIC KEY"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
