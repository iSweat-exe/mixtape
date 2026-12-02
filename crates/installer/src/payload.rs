//! Charge utile de l'installeur : un zip accolé à la fin de l'exécutable.
//!
//! ```text
//! [ installeur ][ zip ][ signature : 64 octets ][ taille du zip : u64 ][ signé : u8 ][ MXTPAYLD ]
//! ```
//!
//! - Le zip contient l'application (`mixtape.exe`, `locales/…`, `themes/…`).
//! - La signature est un ed25519 du SHA-256 du zip : on hache en flux, sans
//!   charger les 40 Mo en mémoire.
//! - La partie « installeur » seule (sans zip) sert de désinstalleur : l'installeur
//!   s'en copie dans le dossier d'installation, voir [`Payload::lean_len`].
//!
//! Sans charge utile, l'installeur tourne en mode démonstration (rien n'est écrit).

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use ed25519_dalek::{Signature, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};
use zip::ZipArchive;

const MAGIC: &[u8; 8] = b"MXTPAYLD";
/// Signature (64) + taille du zip (8) + indicateur « signé » (1) + marque (8).
const TRAILER_LEN: u64 = 64 + 8 + 1 + 8;

/// Clé publique de vérification, fixée à la compilation (`MIXTAPE_SIGNING_PUBKEY`,
/// 32 octets en hexadécimal). Absente : version de développement, non signée.
pub fn embedded_public_key() -> Option<[u8; 32]> {
    option_env!("MIXTAPE_SIGNING_PUBKEY").and_then(parse_hex_32)
}

/// 32 octets en hexadécimal (64 caractères), espaces autour tolérés.
pub fn parse_hex_32(hex: &str) -> Option<[u8; 32]> {
    let hex = hex.trim();
    if hex.len() != 64 || !hex.is_ascii() {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

#[derive(Debug)]
pub enum PayloadError {
    Io(io::Error),
    /// La fin du fichier annonce une charge utile, mais elle est incohérente.
    Corrupt(&'static str),
    Zip(zip::result::ZipError),
}

impl std::fmt::Display for PayloadError {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Corrupt(why) => write!(f, "charge utile corrompue : {why}"),
            Self::Zip(e) => write!(f, "archive illisible : {e}"),
        }
    }
}

impl std::error::Error for PayloadError {}

impl From<io::Error> for PayloadError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<zip::result::ZipError> for PayloadError {
    fn from(e: zip::result::ZipError) -> Self {
        Self::Zip(e)
    }
}

/// Résultat de la vérification de signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verification {
    /// Signature valide pour la clé publique embarquée.
    Verified,
    /// Aucune clé configurée : version de développement, rien à vérifier.
    NoKey,
    /// Une clé est configurée mais la charge utile n'est pas signée.
    Unsigned,
    /// La signature ne correspond pas : fichier modifié ou corrompu.
    Invalid,
}

/// Fichier de la charge utile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Position dans l'archive.
    pub index: usize,
    /// Chemin relatif, séparateurs du système.
    pub path: PathBuf,
    /// Taille décompressée.
    pub size: u64,
    pub is_dir: bool,
}

/// Charge utile trouvée à la fin d'un exécutable.
#[derive(Debug, Clone)]
pub struct Payload {
    file: PathBuf,
    zip_start: u64,
    zip_len: u64,
    signature: Option<[u8; 64]>,
    entries: Vec<Entry>,
}

impl Payload {
    /// Charge utile de l'exécutable en cours, s'il en porte une.
    pub fn from_current_exe() -> Result<Option<Self>, PayloadError> {
        Self::from_file(&std::env::current_exe()?)
    }

    /// Charge utile d'un fichier ; `None` s'il n'en porte pas.
    pub fn from_file(path: &Path) -> Result<Option<Self>, PayloadError> {
        let mut file = File::open(path)?;
        let total = file.metadata()?.len();
        if total < TRAILER_LEN {
            return Ok(None);
        }
        file.seek(SeekFrom::Start(total - TRAILER_LEN))?;
        let mut trailer = [0u8; TRAILER_LEN as usize];
        file.read_exact(&mut trailer)?;
        if &trailer[trailer.len() - 8..] != MAGIC {
            return Ok(None);
        }
        let mut sig = [0u8; 64];
        sig.copy_from_slice(&trailer[..64]);
        let mut len = [0u8; 8];
        len.copy_from_slice(&trailer[64..72]);
        let zip_len = u64::from_le_bytes(len);
        let signed = trailer[72] == 1;
        let zip_start = (total - TRAILER_LEN)
            .checked_sub(zip_len)
            .ok_or(PayloadError::Corrupt("taille annoncée supérieure au fichier"))?;
        let mut payload = Self {
            file: path.to_path_buf(),
            zip_start,
            zip_len,
            signature: signed.then_some(sig),
            entries: Vec::new(),
        };
        payload.entries = payload.read_entries()?;
        Ok(Some(payload))
    }

    fn read_entries(&self) -> Result<Vec<Entry>, PayloadError> {
        let mut archive = self.archive()?;
        let mut entries = Vec::with_capacity(archive.len());
        for index in 0..archive.len() {
            let file = archive.by_index_raw(index)?;
            // `enclosed_name` rejette les chemins absolus et les `..` (zip-slip).
            let path = file
                .enclosed_name()
                .ok_or(PayloadError::Corrupt("chemin dangereux dans l'archive"))?;
            entries.push(Entry { index, path, size: file.size(), is_dir: file.is_dir() });
        }
        Ok(entries)
    }

    /// Ouvre l'archive sans rien charger en mémoire.
    pub fn archive(&self) -> Result<ZipArchive<Section>, PayloadError> {
        let section = Section::open(&self.file, self.zip_start, self.zip_len)?;
        Ok(ZipArchive::new(section)?)
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Taille totale des fichiers une fois extraits.
    pub fn unpacked_size(&self) -> u64 {
        self.entries.iter().map(|e| e.size).sum()
    }

    /// Octets de l'installeur seul (sans la charge utile) au début du fichier.
    pub fn lean_len(&self) -> u64 {
        self.zip_start
    }

    /// Fichier qui porte la charge utile.
    pub fn file(&self) -> &Path {
        &self.file
    }

    pub fn is_signed(&self) -> bool {
        self.signature.is_some()
    }

    /// SHA-256 du zip, calculé en flux.
    pub fn digest(&self) -> io::Result<[u8; 32]> {
        let mut section = Section::open(&self.file, self.zip_start, self.zip_len)?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = section.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(hasher.finalize().into())
    }

    /// Vérifie la signature avec la clé donnée (`None` : pas de clé configurée).
    pub fn verify(
        &self,
        key: Option<&[u8; 32]>,
    ) -> io::Result<Verification> {
        let Some(key) = key else {
            return Ok(Verification::NoKey);
        };
        let Some(sig) = self.signature else {
            return Ok(Verification::Unsigned);
        };
        let Ok(key) = VerifyingKey::from_bytes(key) else {
            return Ok(Verification::Invalid);
        };
        let digest = self.digest()?;
        let signature = Signature::from_bytes(&sig);
        Ok(if key.verify_strict(&digest, &signature).is_ok() {
            Verification::Verified
        } else {
            Verification::Invalid
        })
    }
}

/// Fenêtre de lecture sur une portion d'un fichier (le zip accolé).
#[derive(Debug)]
pub struct Section {
    inner: BufReader<File>,
    start: u64,
    len: u64,
    pos: u64,
}

impl Section {
    fn open(
        path: &Path,
        start: u64,
        len: u64,
    ) -> io::Result<Self> {
        let mut file = File::open(path)?;
        file.seek(SeekFrom::Start(start))?;
        Ok(Self {
            inner: BufReader::with_capacity(64 * 1024, file),
            start,
            len,
            pos: 0,
        })
    }
}

impl Read for Section {
    fn read(
        &mut self,
        buf: &mut [u8],
    ) -> io::Result<usize> {
        let remaining = self.len.saturating_sub(self.pos);
        let want = buf.len().min(usize::try_from(remaining).unwrap_or(usize::MAX));
        if want == 0 {
            return Ok(0);
        }
        let n = self.inner.read(&mut buf[..want])?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for Section {
    fn seek(
        &mut self,
        from: SeekFrom,
    ) -> io::Result<u64> {
        let target = match from {
            SeekFrom::Start(n) => i128::from(n),
            SeekFrom::End(n) => i128::from(self.len) + i128::from(n),
            SeekFrom::Current(n) => i128::from(self.pos) + i128::from(n),
        };
        let target = u64::try_from(target)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "position négative"))?;
        if target != self.pos {
            self.inner.seek(SeekFrom::Start(self.start + target))?;
            self.pos = target;
        }
        Ok(target)
    }
}

/// Accole `zip` à `lean` (l'installeur seul) dans `out`, signé si `key` est donnée.
/// La signature porte sur le SHA-256 du zip.
pub fn write_payload(
    lean: &Path,
    zip: &Path,
    key: Option<&SigningKey>,
    out: &Path,
) -> io::Result<()> {
    use ed25519_dalek::Signer;

    let mut hasher = Sha256::new();
    let mut output = io::BufWriter::new(File::create(out)?);
    io::copy(&mut File::open(lean)?, &mut output)?;
    let mut zip_len = 0u64;
    let mut zip_file = File::open(zip)?;
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = zip_file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        output.write_all(&buf[..n])?;
        zip_len += n as u64;
    }
    let digest: [u8; 32] = hasher.finalize().into();
    let signature = key.map_or([0u8; 64], |k| k.sign(&digest).to_bytes());
    output.write_all(&signature)?;
    output.write_all(&zip_len.to_le_bytes())?;
    output.write_all(&[u8::from(key.is_some())])?;
    output.write_all(MAGIC)?;
    output.flush()
}

/// Fabrique le zip de la charge utile. Chaque entrée associe un nom dans
/// l'archive à un fichier ou à un dossier (parcouru récursivement). Les noms
/// absolus ou contenant `..` sont refusés. L'ordre est stable, pour qu'un même
/// contenu donne un même zip. Renvoie le nombre de fichiers ajoutés.
pub fn build_zip(
    entries: &[(String, PathBuf)],
    out: &Path,
) -> io::Result<usize> {
    fn walk(
        name: &str,
        path: &Path,
        files: &mut Vec<(String, PathBuf)>,
    ) -> io::Result<()> {
        if path.is_dir() {
            let mut children: Vec<_> = std::fs::read_dir(path)?.collect::<Result<_, _>>()?;
            children.sort_by_key(|c| c.file_name());
            for child in children {
                let child_name = format!("{name}/{}", child.file_name().to_string_lossy());
                walk(&child_name, &child.path(), files)?;
            }
            Ok(())
        } else {
            files.push((name.to_owned(), path.to_path_buf()));
            Ok(())
        }
    }

    let mut files = Vec::new();
    for (name, path) in entries {
        let name = name.replace('\\', "/");
        let unsafe_name = name.is_empty()
            || name.starts_with('/')
            || name.contains(':')
            || name.split('/').any(|part| part == ".." || part.is_empty());
        if unsafe_name {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("nom d'archive refusé : {name}"),
            ));
        }
        walk(&name, path, &mut files)?;
    }
    files.sort();
    let mut writer = zip::ZipWriter::new(io::BufWriter::new(File::create(out)?));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, path) in &files {
        writer.start_file(name, options).map_err(io::Error::other)?;
        io::copy(&mut File::open(path)?, &mut writer)?;
    }
    writer.finish().map_err(io::Error::other)?.flush()?;
    Ok(files.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_zip(dir: &Path) -> PathBuf {
        let path = dir.join("payload.zip");
        let mut writer = zip::ZipWriter::new(File::create(&path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        writer.start_file("mixtape.exe", options).unwrap();
        writer.write_all(&[7u8; 4096]).unwrap();
        writer.start_file("locales/fr-FR/main.ftl", options).unwrap();
        writer.write_all(b"app-name = Mixtape\n").unwrap();
        writer.finish().unwrap();
        path
    }

    fn packed(
        dir: &Path,
        key: Option<&SigningKey>,
    ) -> PathBuf {
        let lean = dir.join("setup.exe");
        std::fs::write(&lean, vec![1u8; 1000]).unwrap();
        let out = dir.join("final.exe");
        write_payload(&lean, &sample_zip(dir), key, &out).unwrap();
        out
    }

    #[test]
    fn file_without_payload_has_none() {
        let dir = tempfile::tempdir().unwrap();
        let lean = dir.path().join("setup.exe");
        std::fs::write(&lean, vec![1u8; 500]).unwrap();
        assert!(Payload::from_file(&lean).unwrap().is_none());
    }

    #[test]
    fn reads_entries_and_lean_length() {
        let dir = tempfile::tempdir().unwrap();
        let out = packed(dir.path(), None);
        let payload = Payload::from_file(&out).unwrap().unwrap();
        assert_eq!(payload.lean_len(), 1000);
        assert_eq!(payload.entries().len(), 2);
        assert_eq!(payload.unpacked_size(), 4096 + 19);
        assert!(!payload.is_signed());
    }

    #[test]
    fn signature_verifies_and_detects_tampering() {
        let dir = tempfile::tempdir().unwrap();
        let key = SigningKey::from_bytes(&[9u8; 32]);
        let public = key.verifying_key().to_bytes();
        let out = packed(dir.path(), Some(&key));
        let payload = Payload::from_file(&out).unwrap().unwrap();
        assert_eq!(payload.verify(Some(&public)).unwrap(), Verification::Verified);
        assert_eq!(payload.verify(None).unwrap(), Verification::NoKey);
        let other = SigningKey::from_bytes(&[3u8; 32]).verifying_key().to_bytes();
        assert_eq!(payload.verify(Some(&other)).unwrap(), Verification::Invalid);

        // Un octet du zip modifié : la signature ne correspond plus.
        let mut bytes = std::fs::read(&out).unwrap();
        bytes[1100] ^= 0xFF;
        std::fs::write(&out, bytes).unwrap();
        if let Ok(Some(tampered)) = Payload::from_file(&out) {
            assert_eq!(tampered.verify(Some(&public)).unwrap(), Verification::Invalid);
        }
    }

    #[test]
    fn unsigned_payload_is_refused_when_a_key_is_configured() {
        let dir = tempfile::tempdir().unwrap();
        let out = packed(dir.path(), None);
        let payload = Payload::from_file(&out).unwrap().unwrap();
        let key = SigningKey::from_bytes(&[9u8; 32]).verifying_key().to_bytes();
        assert_eq!(payload.verify(Some(&key)).unwrap(), Verification::Unsigned);
    }

    #[test]
    fn build_zip_walks_directories_in_a_stable_order() {
        let dir = tempfile::tempdir().unwrap();
        let locales = dir.path().join("locales");
        std::fs::create_dir_all(locales.join("fr-FR")).unwrap();
        std::fs::write(locales.join("fr-FR").join("main.ftl"), b"a").unwrap();
        std::fs::write(locales.join("en.ftl"), b"b").unwrap();
        let exe = dir.path().join("app.exe");
        std::fs::write(&exe, b"exe").unwrap();
        let entries = vec![("mixtape.exe".to_owned(), exe), ("locales".to_owned(), locales)];
        let first = dir.path().join("1.zip");
        assert_eq!(build_zip(&entries, &first).unwrap(), 3);
        let mut archive = zip::ZipArchive::new(File::open(&first).unwrap()).unwrap();
        let names: Vec<String> = (0..archive.len())
            .map(|i| archive.by_index(i).unwrap().name().unwrap().to_string())
            .collect();
        assert_eq!(names, ["locales/en.ftl", "locales/fr-FR/main.ftl", "mixtape.exe"]);
    }

    #[test]
    fn build_zip_refuses_dangerous_names() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("f");
        std::fs::write(&file, b"x").unwrap();
        for bad in ["../evil.exe", "/abs.exe", "C:\\evil.exe", "a/../b", "", "a//b"] {
            let result = build_zip(&[(bad.to_owned(), file.clone())], &dir.path().join("z.zip"));
            assert!(result.is_err(), "« {bad} » aurait dû être refusé");
        }
    }

    #[test]
    fn a_zip_slip_archive_is_rejected_when_read() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("evil.zip");
        let mut writer = zip::ZipWriter::new(File::create(&zip_path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        writer.start_file("../../evil.exe", options).unwrap();
        writer.write_all(b"x").unwrap();
        writer.finish().unwrap();
        let lean = dir.path().join("setup.exe");
        std::fs::write(&lean, vec![1u8; 100]).unwrap();
        let out = dir.path().join("final.exe");
        write_payload(&lean, &zip_path, None, &out).unwrap();
        assert!(matches!(Payload::from_file(&out), Err(PayloadError::Corrupt(_))));
    }

    #[test]
    fn a_truncated_trailer_is_not_mistaken_for_a_payload() {
        let dir = tempfile::tempdir().unwrap();
        let out = packed(dir.path(), None);
        let mut bytes = std::fs::read(&out).unwrap();
        // Taille annoncée plus grande que le fichier lui-même.
        let at = bytes.len() - 17;
        bytes[at..at + 8].copy_from_slice(&u64::MAX.to_le_bytes());
        std::fs::write(&out, bytes).unwrap();
        assert!(matches!(Payload::from_file(&out), Err(PayloadError::Corrupt(_))));
    }

    #[test]
    fn a_tiny_file_is_not_a_payload() {
        let dir = tempfile::tempdir().unwrap();
        let tiny = dir.path().join("tiny.exe");
        std::fs::write(&tiny, b"MZ").unwrap();
        assert!(Payload::from_file(&tiny).unwrap().is_none());
    }

    #[test]
    fn extraction_streams_the_right_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let out = packed(dir.path(), None);
        let payload = Payload::from_file(&out).unwrap().unwrap();
        let mut archive = payload.archive().unwrap();
        let exe = payload.entries().iter().find(|e| e.path == Path::new("mixtape.exe")).unwrap();
        let mut bytes = Vec::new();
        archive.by_index(exe.index).unwrap().read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, vec![7u8; 4096]);
    }

    #[test]
    fn the_lean_part_is_the_installer_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let out = packed(dir.path(), None);
        let payload = Payload::from_file(&out).unwrap().unwrap();
        let bytes = std::fs::read(&out).unwrap();
        assert_eq!(&bytes[..payload.lean_len() as usize], vec![1u8; 1000].as_slice());
    }

    #[test]
    fn payload_digest_changes_with_content() {
        let dir = tempfile::tempdir().unwrap();
        let a = Payload::from_file(&packed(dir.path(), None)).unwrap().unwrap();
        let other = tempfile::tempdir().unwrap();
        let lean = other.path().join("setup.exe");
        std::fs::write(&lean, vec![1u8; 1000]).unwrap();
        let zip = other.path().join("z.zip");
        let mut writer = zip::ZipWriter::new(File::create(&zip).unwrap());
        writer
            .start_file("mixtape.exe", zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"different").unwrap();
        writer.finish().unwrap();
        let out = other.path().join("final.exe");
        write_payload(&lean, &zip, None, &out).unwrap();
        let b = Payload::from_file(&out).unwrap().unwrap();
        assert_ne!(a.digest().unwrap(), b.digest().unwrap());
    }

    #[test]
    fn parses_hex_keys() {
        let hex = "00".repeat(31) + "ff";
        assert_eq!(parse_hex_32(&hex).map(|k| k[31]), Some(255));
        assert!(parse_hex_32("abc").is_none());
        assert!(parse_hex_32(&"zz".repeat(32)).is_none());
    }
}
