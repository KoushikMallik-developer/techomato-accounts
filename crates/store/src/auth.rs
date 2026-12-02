//! Users, roles, permissions and login (per company, like Tally's company-level security).
//! Security is off until the first user (an Owner) is created; from then on every
//! business method requires a logged-in user with the right permission. Checks live
//! here in the store, so no desktop shell can bypass them.
use crate::{invalid, Company, Error, Result};
use argon2::password_hash::{
    rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
};
use argon2::Argon2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Perm {
    ManageUsers,
    ManageCompany,
    Masters,
    VoucherCreate,
    /// Alter or cancel posted vouchers.
    VoucherAlter,
    Reports,
    Backup,
    Restore,
    Import,
    AuditLog,
}

impl Perm {
    pub const ALL: [Perm; 10] = [
        Perm::ManageUsers,
        Perm::ManageCompany,
        Perm::Masters,
        Perm::VoucherCreate,
        Perm::VoucherAlter,
        Perm::Reports,
        Perm::Backup,
        Perm::Restore,
        Perm::Import,
        Perm::AuditLog,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    /// Everything, including users and restore.
    Owner,
    /// Day-to-day accounting: masters, vouchers (incl. alteration), reports, backup, import.
    Accountant,
    /// Enters new vouchers and masters; sees the Day Book only.
    DataEntry,
    /// Read-only reports.
    Viewer,
}

impl Role {
    pub fn allows(self, p: Perm) -> bool {
        use Perm::*;
        match self {
            Role::Owner => true,
            Role::Accountant => !matches!(p, ManageUsers | ManageCompany | Restore),
            Role::DataEntry => matches!(p, Masters | VoucherCreate),
            Role::Viewer => matches!(p, Reports),
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Owner => "Owner",
            Role::Accountant => "Accountant",
            Role::DataEntry => "DataEntry",
            Role::Viewer => "Viewer",
        }
    }
    pub fn parse(s: &str) -> Option<Role> {
        [Role::Owner, Role::Accountant, Role::DataEntry, Role::Viewer]
            .into_iter()
            .find(|r| r.as_str() == s)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub role: Role,
    pub active: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UserInput {
    pub id: Option<i64>,
    pub username: String,
    pub role: Role,
    /// Required for new users; when altering, empty keeps the current password.
    #[serde(default)]
    pub password: String,
    #[serde(default = "yes")]
    pub active: bool,
}
fn yes() -> bool {
    true
}

const MIN_PASSWORD: usize = 8;

fn hash(password: &str) -> Result<String> {
    if password.chars().count() < MIN_PASSWORD {
        return invalid(format!(
            "Password must be at least {MIN_PASSWORD} characters"
        ));
    }
    Argon2::default()
        .hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng))
        .map(|h| h.to_string())
        .map_err(|e| Error::Invalid(format!("Could not hash password: {e}")))
}

fn verify(password: &str, stored: &str) -> bool {
    PasswordHash::new(stored)
        .map(|h| {
            Argon2::default()
                .verify_password(password.as_bytes(), &h)
                .is_ok()
        })
        .unwrap_or(false)
}

type UserRow = (i64, String, String, bool);
fn to_user((id, username, role, active): UserRow) -> User {
    User {
        id,
        username,
        role: Role::parse(&role).unwrap_or(Role::Viewer),
        active,
    }
}

impl Company {
    pub fn security_enabled(&self) -> bool {
        self.security
    }

    pub fn current_user(&self) -> Option<&User> {
        self.user.as_ref()
    }

    pub(crate) fn username(&self) -> String {
        self.user
            .as_ref()
            .map(|u| u.username.clone())
            .unwrap_or_default()
    }

    /// Permissions of the current session (all of them while security is off).
    pub fn permissions(&self) -> Vec<Perm> {
        Perm::ALL
            .into_iter()
            .filter(|p| self.require(*p).is_ok())
            .collect()
    }

    pub fn require(&self, p: Perm) -> Result<()> {
        if !self.security {
            return Ok(());
        }
        match &self.user {
            None => invalid("Please log in to this company"),
            Some(u) if u.role.allows(p) => Ok(()),
            Some(u) => invalid(format!(
                "{} ({}) is not allowed to do this ({p:?})",
                u.username,
                u.role.as_str()
            )),
        }
    }

    pub(crate) fn require_any(&self, ps: &[Perm]) -> Result<()> {
        if ps.iter().any(|p| self.require(*p).is_ok()) {
            Ok(())
        } else {
            self.require(ps[0])
        }
    }

    pub(crate) fn require_login(&self) -> Result<()> {
        if self.security && self.user.is_none() {
            return invalid("Please log in to this company");
        }
        Ok(())
    }

    pub async fn login(&mut self, username: &str, password: &str) -> Result<User> {
        let row: Option<(i64, String, String, bool, String)> = sqlx::query_as(
            "SELECT id, username, role, active, password_hash FROM users WHERE username = ?",
        )
        .bind(username.trim())
        .fetch_optional(&self.pool)
        .await?;
        let ok = matches!(&row, Some((_, _, _, true, h)) if verify(password, h));
        sqlx::query("INSERT INTO login_history (username, success) VALUES (?, ?)")
            .bind(username.trim())
            .bind(ok)
            .execute(&self.pool)
            .await?;
        if !ok {
            // Same message for unknown user, wrong password and disabled user.
            return invalid("Invalid username or password");
        }
        let (id, name, role, active, _) = row.unwrap();
        let user = to_user((id, name, role, active));
        self.user = Some(user.clone());
        self.audit("login", "user", Some(id), "").await?;
        Ok(user)
    }

    pub fn logout(&mut self) {
        self.user = None;
    }

    pub async fn users(&self) -> Result<Vec<User>> {
        self.require(Perm::ManageUsers)?;
        Ok(sqlx::query_as::<_, UserRow>(
            "SELECT id, username, role, active FROM users ORDER BY username",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(to_user)
        .collect())
    }

    /// Create or alter a user. The very first user enables security, must be an Owner,
    /// and is logged in immediately.
    pub async fn save_user(&mut self, u: UserInput) -> Result<i64> {
        let first = !self.security;
        if first {
            if u.role != Role::Owner || u.id.is_some() {
                return invalid("The first user must be an Owner");
            }
        } else {
            self.require(Perm::ManageUsers)?;
        }
        let username = u.username.trim().to_string();
        if username.is_empty() {
            return invalid("User name is required");
        }
        let id = if let Some(id) = u.id {
            let owners_after: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM users WHERE role='Owner' AND active=1 AND id <> ?",
            )
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
            if owners_after == 0 && (u.role != Role::Owner || !u.active) {
                return invalid("At least one active Owner is required");
            }
            if !u.password.is_empty() {
                sqlx::query("UPDATE users SET password_hash=? WHERE id=?")
                    .bind(hash(&u.password)?)
                    .bind(id)
                    .execute(&self.pool)
                    .await?;
            }
            sqlx::query("UPDATE users SET username=?, role=?, active=? WHERE id=?")
                .bind(&username)
                .bind(u.role.as_str())
                .bind(u.active)
                .bind(id)
                .execute(&self.pool)
                .await
                .map_err(|e| dup(e, &username))?;
            self.audit(
                "alter",
                "user",
                Some(id),
                &format!("{username} {}", u.role.as_str()),
            )
            .await?;
            if self.user.as_ref().map(|x| x.id) == Some(id) {
                self.user = Some(User {
                    id,
                    username,
                    role: u.role,
                    active: u.active,
                });
            }
            id
        } else {
            let id = sqlx::query(
                "INSERT INTO users (username, password_hash, role, active) VALUES (?,?,?,?)",
            )
            .bind(&username)
            .bind(hash(&u.password)?)
            .bind(u.role.as_str())
            .bind(u.active)
            .execute(&self.pool)
            .await
            .map_err(|e| dup(e, &username))?
            .last_insert_rowid();
            if first {
                self.security = true;
                self.user = Some(User {
                    id,
                    username: username.clone(),
                    role: Role::Owner,
                    active: true,
                });
            }
            self.audit(
                "create",
                "user",
                Some(id),
                &format!("{username} {}", u.role.as_str()),
            )
            .await?;
            id
        };
        Ok(id)
    }

    pub async fn change_password(&self, old: &str, new: &str) -> Result<()> {
        let me = self
            .user
            .as_ref()
            .ok_or_else(|| Error::Invalid("Not logged in".into()))?;
        let stored: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id=?")
            .bind(me.id)
            .fetch_one(&self.pool)
            .await?;
        if !verify(old, &stored) {
            return invalid("Current password is wrong");
        }
        sqlx::query("UPDATE users SET password_hash=? WHERE id=?")
            .bind(hash(new)?)
            .bind(me.id)
            .execute(&self.pool)
            .await?;
        self.audit("password", "user", Some(me.id), "").await
    }

    pub async fn login_history(&self, limit: i64) -> Result<Vec<(String, String, bool)>> {
        self.require(Perm::ManageUsers)?;
        Ok(sqlx::query_as(
            "SELECT at, username, success FROM login_history ORDER BY id DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?)
    }
}

fn dup(e: sqlx::Error, name: &str) -> Error {
    match &e {
        sqlx::Error::Database(d) if d.message().contains("UNIQUE") => {
            Error::Invalid(format!("User '{name}' already exists"))
        }
        _ => e.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_matrix() {
        assert!(Role::Owner.allows(Perm::ManageUsers));
        assert!(Role::Accountant.allows(Perm::VoucherAlter));
        assert!(!Role::Accountant.allows(Perm::Restore));
        assert!(Role::DataEntry.allows(Perm::VoucherCreate));
        assert!(!Role::DataEntry.allows(Perm::VoucherAlter));
        assert!(!Role::DataEntry.allows(Perm::Reports));
        assert!(Role::Viewer.allows(Perm::Reports));
        assert!(!Role::Viewer.allows(Perm::VoucherCreate));
    }

    #[test]
    fn password_hash_roundtrip() {
        let h = hash("correct horse").unwrap();
        assert!(h.starts_with("$argon2"));
        assert!(verify("correct horse", &h));
        assert!(!verify("wrong horse", &h));
        assert!(hash("short").is_err());
    }
}
