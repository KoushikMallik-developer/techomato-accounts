//! Backup (consistent online snapshot via VACUUM INTO) and safe restore.
//! Restore never destroys the live company: it verifies the backup, copies it to a
//! temp file, keeps the current file as `*.pre-restore-<timestamp>`, then swaps.
use crate::{connect, invalid, Company, CompanySummary, Perm, Result};
use std::path::Path;

async fn verify(path: &Path) -> Result<CompanySummary> {
    let pool = connect(path, false, true).await?;
    let check: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(&pool)
        .await?;
    let row: Option<(String, String)> =
        sqlx::query_as("SELECT name, fy_start FROM company WHERE id=1")
            .fetch_optional(&pool)
            .await?;
    pool.close().await;
    if check != "ok" {
        return invalid(format!("Backup failed integrity check: {check}"));
    }
    let (name, fy_start) =
        row.ok_or_else(|| crate::Error::Invalid("Backup has no company record".into()))?;
    Ok(CompanySummary {
        path: path.display().to_string(),
        name,
        fy_start,
    })
}

/// Preview a backup file before restoring it.
pub async fn inspect_backup(path: &Path) -> Result<CompanySummary> {
    verify(path).await
}

impl Company {
    /// Write a verified snapshot to `dest` (must not exist).
    pub async fn backup(&self, dest: &Path) -> Result<CompanySummary> {
        self.require(Perm::Backup)?;
        if dest.exists() {
            return invalid(format!("{} already exists", dest.display()));
        }
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir)?;
        }
        sqlx::query("VACUUM INTO ?")
            .bind(dest.display().to_string())
            .execute(&self.pool)
            .await?;
        let summary = verify(dest).await;
        sqlx::query("INSERT INTO backup_history (path, verified) VALUES (?, ?)")
            .bind(dest.display().to_string())
            .bind(summary.is_ok())
            .execute(&self.pool)
            .await?;
        self.audit("backup", "company", None, &dest.display().to_string())
            .await?;
        summary
    }

    pub async fn backup_history(&self) -> Result<Vec<(String, String, bool)>> {
        self.require(Perm::Backup)?;
        Ok(
            sqlx::query_as("SELECT at, path, verified FROM backup_history ORDER BY id DESC")
                .fetch_all(&self.pool)
                .await?,
        )
    }
}

/// Restore `backup` over `target`. The target company must be closed by the caller.
/// Returns the path where the previous company file was preserved (if any).
pub async fn restore(backup: &Path, target: &Path) -> Result<Option<String>> {
    verify(backup).await?;
    let tmp = target.with_extension("tacc.restoring");
    std::fs::copy(backup, &tmp)?;
    if let Err(e) = verify(&tmp).await {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    let kept = if target.exists() {
        let ts = chrono::Local::now().format("%Y%m%d-%H%M%S");
        let kept = target.with_extension(format!("tacc.pre-restore-{ts}"));
        std::fs::rename(target, &kept)?;
        Some(kept.display().to_string())
    } else {
        None
    };
    if let Err(e) = std::fs::rename(&tmp, target) {
        // Put the original back so the company is never left missing.
        if let Some(k) = &kept {
            std::fs::rename(k, target)?;
        }
        return Err(e.into());
    }
    Ok(kept)
}
