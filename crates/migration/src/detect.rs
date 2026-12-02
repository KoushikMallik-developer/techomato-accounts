//! Read-only discovery of Tally installations and company data folders on Windows.
//! Never writes, renames or opens source files for writing.
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct Installation {
    pub path: String,
    pub product: String,
    /// Company data folders (Tally stores each company in a numbered folder, e.g. 10000).
    pub data_dirs: Vec<String>,
    pub companies: Vec<String>,
    /// Exported XML files found next to the installation.
    pub exports: Vec<String>,
}

fn is_company_folder(p: &Path) -> bool {
    p.is_dir()
        && p.file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.len() >= 5 && n.bytes().all(|b| b.is_ascii_digit()))
            .unwrap_or(false)
}

/// Company folders directly inside `dir`.
pub fn companies_in(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| is_company_folder(p))
        .map(|p| p.display().to_string())
        .collect()
}

/// `Data=` path from tally.ini, if present.
fn ini_data_dir(install: &Path) -> Option<PathBuf> {
    let ini = fs::read_to_string(install.join("tally.ini")).ok()?;
    ini.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        k.trim().eq_ignore_ascii_case("Data").then(|| {
            let v = PathBuf::from(v.trim());
            if v.is_absolute() {
                v
            } else {
                install.join(v)
            }
        })
    })
}

pub fn inspect(install: &Path) -> Option<Installation> {
    let exe = ["tally.exe", "tallyprime.exe", "tally9.exe", "tally72.exe"]
        .into_iter()
        .find(|e| install.join(e).is_file())?;
    let mut data_dirs: Vec<PathBuf> = vec![install.join("Data"), install.join("data")];
    if let Some(d) = ini_data_dir(install) {
        data_dirs.insert(0, d);
    }
    data_dirs.retain(|d| d.is_dir());
    data_dirs.dedup_by(|a, b| {
        a.to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy())
    });
    let companies = data_dirs.iter().flat_map(|d| companies_in(d)).collect();
    let exports = fs::read_dir(install)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .map(|x| x.eq_ignore_ascii_case("xml"))
                .unwrap_or(false)
        })
        .map(|p| p.display().to_string())
        .collect();
    Some(Installation {
        path: install.display().to_string(),
        product: if exe == "tallyprime.exe"
            || install.to_string_lossy().to_lowercase().contains("prime")
        {
            "TallyPrime".into()
        } else {
            "Tally.ERP 9 or earlier".into()
        },
        data_dirs: data_dirs.iter().map(|d| d.display().to_string()).collect(),
        companies,
        exports,
    })
}

/// Scan common install roots for folders whose name starts with "Tally".
/// shortcut: no registry lookup yet; covers default install locations only. Add a
/// HKLM\SOFTWARE\...\Uninstall scan when users report non-default installs being missed.
pub fn detect() -> Vec<Installation> {
    let mut roots: Vec<PathBuf> = ["C:\\", "D:\\", "E:\\"].iter().map(PathBuf::from).collect();
    for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
        if let Ok(p) = std::env::var(var) {
            roots.push(PathBuf::from(p));
        }
    }
    let mut found: Vec<Installation> = Vec::new();
    for root in roots {
        for entry in fs::read_dir(&root).into_iter().flatten().flatten() {
            let p = entry.path();
            let tally_named = p
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.to_lowercase().starts_with("tally"))
                .unwrap_or(false);
            if tally_named && p.is_dir() && !found.iter().any(|f| Path::new(&f.path) == p) {
                found.extend(inspect(&p));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspects_fake_install_read_only() {
        let dir = std::env::temp_dir().join(format!("tally-detect-{}", std::process::id()));
        fs::create_dir_all(dir.join("Data/10000")).unwrap();
        fs::create_dir_all(dir.join("Data/notacompany")).unwrap();
        fs::write(dir.join("tally.exe"), b"").unwrap();
        let inst = inspect(&dir).unwrap();
        assert_eq!(inst.companies.len(), 1);
        assert!(inst.companies[0].ends_with("10000"));
        fs::remove_dir_all(&dir).unwrap();
    }
}
