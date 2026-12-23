use std::error::Error;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs};

use honeyamp_plugins::catalog::{Release, SourceTrust};
use honeyamp_plugins::{MAX_MESSAGE, Manifest, Package, Runtime};
use serde::{Deserialize, Serialize};

const SOURCE: &str = "honeyamp.official";
const PACKAGES: &str = "https://raw.githubusercontent.com/archhaze24/honeyamp-plugins/main/catalog/packages";
const LIFETIME: u64 = 30 * 24 * 60 * 60;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    schema: u32,
    source: String,
    revision: u64,
    expires: u64,
    releases: Vec<Release>,
    revoked: Vec<[u8; 32]>,
}

fn filename(package: &Package) -> String {
    let manifest = package.manifest();
    format!("{}-{}.hamp", manifest.id, manifest.version)
}

fn catalog(revision: u64, now: u64, packages: &[Package], previous: Option<Catalog>) -> Result<Catalog, String> {
    if revision == 0 || previous.as_ref().is_some_and(|old| revision <= old.revision) {
        return Err("catalog revision must be positive and newer than the checked-in revision".into());
    }
    let mut releases = Vec::new();
    for package in packages {
        let manifest = package.manifest();
        releases.push(Release {
            id: manifest.id.clone(),
            version: manifest.version.clone(),
            url: format!("{PACKAGES}/{}", filename(package)),
            size: package.bytes().len() as u64,
            sha256: package.digest(),
        });
    }
    let mut revoked = Vec::new();
    if let Some(old) = previous {
        if old.schema != 1 || old.source != SOURCE {
            return Err("unexpected schema or source in catalog/plugins.json".into());
        }
        revoked = old.revoked;
        for release in &releases {
            if revoked.contains(&release.sha256) {
                return Err(format!("{} {} has been revoked", release.id, release.version));
            }
            if old
                .releases
                .iter()
                .any(|r| r.id == release.id && r.version == release.version && r.sha256 != release.sha256)
            {
                return Err(format!("{} changed without a version bump", release.id));
            }
        }
    }
    Ok(Catalog { schema: 1, source: SOURCE.into(), revision, expires: now + LIFETIME, releases, revoked })
}

fn build(name: &str, target: &Path) -> Result<Package, Box<dyn Error>> {
    let manifest = Manifest::parse(&fs::read(format!("plugins/{name}/plugin.json"))?)?;
    if manifest.id != format!("honeyamp.{name}") || manifest.runtime != Runtime::Wasm {
        return Err(format!("unexpected plugin ID or runtime for {name}").into());
    }
    let path = target.join("wasm32-unknown-unknown/release").join(format!("{name}.wasm"));
    let wasm = fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(Package::build(&manifest, &wasm)?)
}

fn native_bundle(name: &str, target: &Path) -> Result<Package, Box<dyn Error>> {
    let manifest = Manifest::parse(&fs::read(format!("plugins/{name}/plugin.json"))?)?;
    let file = format!("{}-{}.hamp", manifest.id, manifest.version);
    let path = target.join(&file);
    let bytes = match fs::read(&path) {
        Err(e) if e.kind() == ErrorKind::NotFound => fs::read(Path::new("catalog/packages").join(&file))?,
        result => result?,
    };
    let package = Package::parse(bytes)?;
    if manifest.id != format!("honeyamp.{name}")
        || serde_json::to_value(&manifest)? != serde_json::to_value(package.manifest())?
    {
        return Err(format!("unexpected manifest for {file}").into());
    }
    check_runtime(&package)?;
    Ok(package)
}

fn check_runtime(package: &Package) -> Result<(), Box<dyn Error>> {
    let manifest = package.manifest();
    if manifest.id == "honeyamp.spotify" {
        if manifest.runtime != Runtime::Native
            || !package.payload().starts_with(b"HNAT\x01")
            || !manifest.account.as_ref().is_some_and(|a| a.client_id.is_none())
        {
            return Err("expected a native Spotify bundle without a shared client ID".into());
        }
    } else if manifest.runtime != Runtime::Wasm {
        return Err(format!("expected a Wasm package for {}", manifest.id).into());
    }
    Ok(())
}

fn public_key(hex: &str) -> Result<[u8; 32], String> {
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("expected 64 hex digits for the public key".into());
    }
    let mut bytes = [0; 32];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).map_err(|e| e.to_string())?;
    }
    Ok(bytes)
}

fn verify(
    key: [u8; 32],
    metadata: &[u8],
    signature: &[u8],
    now: u64,
    load: impl Fn(&str) -> std::io::Result<Vec<u8>>,
) -> Result<usize, Box<dyn Error>> {
    let mut trust = SourceTrust::new(SOURCE.into(), key)?;
    let signed = trust.verify(metadata, signature, now)?;
    let parsed: Catalog = serde_json::from_slice(metadata)?;
    if parsed.releases.len() != signed.releases().len() {
        return Err("catalog lists a revoked package".into());
    }
    for release in signed.releases() {
        let file = format!("{}-{}.hamp", release.id, release.version);
        if release.url != format!("{PACKAGES}/{file}") {
            return Err(format!("unexpected URL for {file}").into());
        }
        let pkg = Package::parse(load(&file)?)?;
        trust.check_package(&signed, release, &pkg, now)?;
        check_runtime(&pkg)?;
    }
    Ok(signed.releases().len())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args_os().skip(1);
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let first = args.next();
    if first.as_deref() == Some(std::ffi::OsStr::new("verify")) {
        let (Some(folder), Some(key), None) = (args.next(), args.next(), args.next()) else {
            return Err("usage: honeyamp-catalog verify CATALOG_DIR PUBLIC_KEY_HEX".into());
        };
        let folder = Path::new(&folder);
        let count = verify(
            public_key(key.to_str().ok_or("invalid public key")?)?,
            &fs::read(folder.join("plugins.json"))?,
            &fs::read(folder.join("plugins.json.sig"))?,
            now,
            |file| fs::read(folder.join("packages").join(file)),
        )?;
        println!("Verified catalog signature and {count} packages.");
        return Ok(());
    }
    let (Some(revision), Some(output), None) = (first, args.next(), args.next()) else {
        return Err("usage: honeyamp-catalog REVISION OUTPUT_DIR | verify CATALOG_DIR PUBLIC_KEY_HEX".into());
    };
    let revision = revision.to_str().ok_or("invalid revision")?.parse()?;
    let previous = match fs::read("catalog/plugins.json") {
        Ok(bytes) => Some(serde_json::from_slice(&bytes)?),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    let target = PathBuf::from(env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| "target".into()));
    let packages = [
        build("lrclib", &target)?,
        build("artist-pictures", &target)?,
        build("yandex-music", &target)?,
        native_bundle("spotify", &target)?,
    ];
    let mut metadata = serde_json::to_vec_pretty(&catalog(revision, now, &packages, previous)?)?;
    metadata.push(b'\n');
    if metadata.len() > MAX_MESSAGE {
        return Err("catalog exceeds the player size limit".into());
    }

    fs::create_dir(&output)?;
    let directory = Path::new(&output).join("catalog");
    let archives = directory.join("packages");
    fs::create_dir_all(&archives)?;
    for package in packages {
        fs::write(archives.join(filename(&package)), package.bytes())?;
    }
    fs::write(directory.join("plugins.json"), metadata)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packages() -> [Package; 1] {
        let json = br#"{"api":1,"id":"example","name":"Example","version":"1.0.0","runtime":"wasm"}"#;
        [Package::build(&Manifest::parse(json).unwrap(), b"\0asm\x01\0\0\0").unwrap()]
    }

    #[test]
    fn catalog_rejects_an_unbundled_executable_even_for_spotify() {
        let manifest = Manifest::parse(include_bytes!("../../plugins/spotify/plugin.json")).unwrap();
        let package = Package::build(&manifest, b"#!/bin/sh\nexit 0\n").unwrap();
        assert!(check_runtime(&package).is_err());
        let mut other = manifest;
        other.id = "example".into();
        let package = Package::build(&other, b"#!/bin/sh\nexit 0\n").unwrap();
        assert!(check_runtime(&package).is_err());
    }

    #[test]
    fn verify_requires_the_pinned_key_exact_files_and_a_current_catalog() {
        use ed25519_dalek::{Signer, SigningKey};
        let packages = packages();
        let signer = SigningKey::from_bytes(&[1; 32]);
        let key = signer.verifying_key().to_bytes();
        let bytes = serde_json::to_vec(&catalog(1, 0, &packages, None).unwrap()).unwrap();
        let sig = signer.sign(&bytes).to_bytes();
        let load = |file: &str| {
            assert_eq!(file, "example-1.0.0.hamp");
            Ok(packages[0].bytes().to_vec())
        };
        assert_eq!(verify(key, &bytes, &sig, 0, load).unwrap(), 1);
        assert!(verify(key, &bytes, &sig, LIFETIME, load).is_err());
        assert!(verify(key, &bytes, &sig, 0, |_| Ok(vec![])).is_err());
        assert!(verify(key, &bytes, &[0; 64], 0, load).is_err());
        assert!(verify(SigningKey::from_bytes(&[2; 32]).verifying_key().to_bytes(), &bytes, &sig, 0, load).is_err());
        assert_eq!(public_key(&"ab".repeat(32)).unwrap(), [171; 32]);
        assert!(public_key(&"é".repeat(32)).is_err());
    }

    #[test]
    fn refresh_preserves_revocations_and_describes_the_archive() {
        let packages = packages();
        let mut old = catalog(1, 0, &packages, None).unwrap();
        old.revoked.push([1; 32]);
        let next = catalog(2, 100, &packages, Some(old)).unwrap();
        assert_eq!(next.revoked, [[1; 32]]);
        assert_eq!(next.expires, 2_592_100);
        let release = &next.releases[0];
        assert_eq!(release.url, format!("{PACKAGES}/example-1.0.0.hamp"));
        assert_eq!(release.sha256, packages[0].digest());
        assert_eq!(release.size, packages[0].bytes().len() as u64);
    }

    #[test]
    fn rejects_stale_revisions_replaced_archives_and_revoked_packages() {
        let packages = packages();
        let previous = || catalog(2, 0, &packages, None).unwrap();
        assert!(catalog(0, 0, &packages, None).is_err());
        for revision in [1, 2] {
            assert!(catalog(revision, 0, &packages, Some(previous())).is_err());
        }
        let mut old = previous();
        old.releases[0].sha256 = [0; 32];
        assert!(catalog(3, 0, &packages, Some(old)).is_err());
        let mut old = previous();
        old.revoked.push(packages[0].digest());
        assert!(catalog(3, 0, &packages, Some(old)).is_err());
    }
}
