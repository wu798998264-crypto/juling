use sha2::{Digest, Sha256};
use std::{fs, io, path::{Path, PathBuf}};

fn home(data: &Path, id: &str) -> PathBuf {
    data.join("agy-independent")
        .join(format!("{:x}", Sha256::digest(id.as_bytes())))
}

// Reject redirects before descending into any profile component.
pub(super) fn profile(data: &Path, id: &str) -> io::Result<PathBuf> {
    let home = home(data, id);
    let gemini = home.join(".gemini");
    let profile = gemini.join("antigravity-cli");
    if !data.is_absolute() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    for path in [
        home.parent().expect("profile root"),
        &home,
        &gemini,
        &profile,
    ] {
        {
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            if let Err(error) = builder.create(path) {
                if error.kind() != io::ErrorKind::AlreadyExists {
                    return Err(error);
                }
            }
        }
        let meta = path.symlink_metadata()?;
        if !meta.is_dir() || meta.file_type().is_symlink() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                return Err(io::ErrorKind::InvalidInput.into());
            }
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if meta.permissions().mode() & 0o077 != 0 {
                fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
            }
        }
    }
    Ok(home)
}

pub(super) fn compatible(output: &[u8]) -> bool {
    let Ok(s) = std::str::from_utf8(output) else { return false };
    let version = s.trim().trim_start_matches("agy ").trim_start_matches('v')
        .split(['-', '+', ' ', '\r', '\n']).next().unwrap_or_default();
    let mut parts = version.split('.').map(str::parse::<u32>);
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(Ok(a)), Some(Ok(b)), Some(Ok(c)), None) => (a, b, c) >= (1, 5, 22),
        _ => false,
    }
}

#[cfg(test)]
mod isolated_cli_tests {
    use super::*;

    #[test]
    fn only_supported_versions_start() {
        for v in ["agy 1.5.22", "v1.6.0", "2.0.0+release"] {
            assert!(compatible(v.as_bytes()));
        }
        for v in ["1.5.21", "agy 1.5", "bad", "1.6.0.1"] {
            assert!(!compatible(v.as_bytes()));
        }
    }

    #[test]
    fn profiles_use_stable_directories_without_copying_login_files() {
        let data = tempfile::tempdir().unwrap();
        let a = profile(data.path(), "../a").unwrap();
        let b = profile(data.path(), "b").unwrap();
        assert_ne!(a, b);
        assert!(a.starts_with(data.path().join("agy-independent")));
        assert_eq!(profile(data.path(), "../a").unwrap(), a);
        assert_eq!(fs::read_dir(a.join(".gemini/antigravity-cli")).unwrap().count(), 0);
        assert!(!data.path().join(".gemini").exists());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_links_to_the_default_directory() {
        let data = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(other.path(), data.path().join("agy-independent")).unwrap();
        assert!(profile(data.path(), "b").is_err());
        assert_eq!(fs::read_dir(other.path()).unwrap().count(), 0);
    }
}
