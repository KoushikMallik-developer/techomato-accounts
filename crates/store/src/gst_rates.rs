//! HSN/SAC rate master with effective dates. Rates are data, never code: when the
//! government changes a rate, add a row with the new effective date.
use crate::{check_date, invalid, Company, Perm, Result};
use serde::{Deserialize, Serialize};
use techomato_engine::gst::validate_hsn;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct GstRate {
    pub id: Option<i64>,
    pub hsn: String,
    #[serde(default)]
    pub description: String,
    pub rate_bp: i64,
    #[serde(default)]
    pub cess_bp: i64,
    pub effective_from: String,
}

impl Company {
    pub async fn gst_rates(&self) -> Result<Vec<GstRate>> {
        self.require_login()?;
        Ok(sqlx::query_as("SELECT id, hsn, description, rate_bp, cess_bp, effective_from FROM gst_rates ORDER BY hsn, effective_from")
            .fetch_all(&self.pool)
            .await?)
    }

    pub async fn save_gst_rate(&self, r: GstRate) -> Result<i64> {
        self.require(Perm::Masters)?;
        let hsn = r.hsn.trim();
        if hsn.is_empty() {
            return invalid("HSN/SAC is required");
        }
        validate_hsn(hsn)?;
        check_date(&r.effective_from)?;
        if !(0..=10_000).contains(&r.rate_bp) || !(0..=10_000).contains(&r.cess_bp) {
            return invalid("Rates must be between 0% and 100%");
        }
        let dup = |e: sqlx::Error| match &e {
            sqlx::Error::Database(d) if d.message().contains("UNIQUE") => {
                crate::Error::Invalid(format!(
                    "HSN {hsn} already has a rate effective from {}",
                    r.effective_from
                ))
            }
            _ => e.into(),
        };
        let id = match r.id {
            Some(id) => {
                sqlx::query("UPDATE gst_rates SET hsn=?, description=?, rate_bp=?, cess_bp=?, effective_from=? WHERE id=?")
                    .bind(hsn).bind(r.description.trim()).bind(r.rate_bp).bind(r.cess_bp).bind(&r.effective_from).bind(id)
                    .execute(&self.pool).await.map_err(dup)?;
                id
            }
            None => sqlx::query("INSERT INTO gst_rates (hsn, description, rate_bp, cess_bp, effective_from) VALUES (?,?,?,?,?)")
                .bind(hsn).bind(r.description.trim()).bind(r.rate_bp).bind(r.cess_bp).bind(&r.effective_from)
                .execute(&self.pool).await.map_err(dup)?
                .last_insert_rowid(),
        };
        self.audit(
            "save",
            "gst rate",
            Some(id),
            &format!("{hsn} {}bp from {}", r.rate_bp, r.effective_from),
        )
        .await?;
        Ok(id)
    }

    pub async fn delete_gst_rate(&self, id: i64) -> Result<()> {
        self.require(Perm::Masters)?;
        sqlx::query("DELETE FROM gst_rates WHERE id=?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        self.audit("delete", "gst rate", Some(id), "").await
    }

    /// Rate (bp) and cess (bp) for an HSN/SAC on a date: longest matching prefix, latest
    /// effective date not after `date`. None when the master has no entry.
    pub async fn rate_for_hsn(&self, hsn: &str, date: &str) -> Result<Option<(u32, u32)>> {
        let hsn = hsn.trim();
        if hsn.is_empty() {
            return Ok(None);
        }
        let row: Option<(i64, i64)> = sqlx::query_as(
            "SELECT rate_bp, cess_bp FROM gst_rates WHERE substr(?1, 1, length(hsn)) = hsn AND effective_from <= ?2
             ORDER BY length(hsn) DESC, effective_from DESC LIMIT 1",
        )
        .bind(hsn)
        .bind(date)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|(r, c)| (r as u32, c as u32)))
    }

    /// Effective GST rate and cess for a stock item on a date: rate master first, then the
    /// item's own rate; 0 for exempt / nil-rated / non-GST items.
    pub async fn rate_for_item(&self, item_id: i64, date: &str) -> Result<(u32, u32)> {
        self.require_login()?;
        let (hsn, own, nature): (String, i64, String) =
            sqlx::query_as("SELECT hsn, gst_rate_bp, tax_nature FROM stock_items WHERE id=?")
                .bind(item_id)
                .fetch_optional(&self.pool)
                .await?
                .ok_or_else(|| crate::Error::Invalid("Stock item not found".into()))?;
        if nature != "Taxable" {
            return Ok((0, 0));
        }
        Ok(self
            .rate_for_hsn(&hsn, date)
            .await?
            .unwrap_or((own as u32, 0)))
    }
}
