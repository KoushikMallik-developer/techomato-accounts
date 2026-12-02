//! Currencies, exchange rates, foreign-currency line validation and revaluation report.
use crate::{check_date, invalid, Company, Perm, Result};
use serde::{Deserialize, Serialize};
use techomato_engine::forex::to_base_paise;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Currency {
    pub id: Option<i64>,
    pub symbol: String,
    #[serde(default)]
    pub name: String,
    #[serde(default = "two")]
    pub decimals: i64,
}
fn two() -> i64 {
    2
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ExchangeRate {
    pub currency_id: i64,
    pub date: String,
    pub rate_e4: i64,
}

/// Foreign amount and rate for the journal line at `line`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LineForex {
    pub line: usize,
    pub amount: i64,
    pub rate_e4: i64,
}

#[derive(Debug, Serialize)]
pub struct ForexRow {
    pub ledger: String,
    pub symbol: String,
    /// Signed minor units (+Dr).
    pub fc_balance: i64,
    pub book_inr: i64,
    pub rate_e4: Option<i64>,
    pub revalued_inr: Option<i64>,
    /// Revalued less book (+ means more debit / less credit). Shown only; never posted automatically.
    pub difference: Option<i64>,
}

impl Company {
    pub async fn currencies(&self) -> Result<Vec<Currency>> {
        self.require_login()?;
        Ok(
            sqlx::query_as("SELECT id,symbol,name,decimals FROM currencies ORDER BY symbol")
                .fetch_all(&self.pool)
                .await?,
        )
    }

    pub async fn save_currency(&self, c: Currency) -> Result<i64> {
        self.require(Perm::Masters)?;
        let symbol = c.symbol.trim().to_ascii_uppercase();
        if symbol.is_empty() || symbol.len() > 8 {
            return invalid("Currency symbol is required (up to 8 characters)");
        }
        if !(0..=3).contains(&c.decimals) {
            return invalid("Decimal places must be 0 to 3");
        }
        let base = self.info().await?.currency;
        if symbol.eq_ignore_ascii_case(&base) {
            return invalid(format!("{symbol} is the company's base currency"));
        }
        let dup = |e: sqlx::Error| match &e {
            sqlx::Error::Database(d) if d.message().contains("UNIQUE") => {
                crate::Error::Invalid(format!("Currency {symbol} already exists"))
            }
            _ => e.into(),
        };
        let id = match c.id {
            Some(id) => {
                let used: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM journal_lines WHERE forex_amount IS NOT NULL AND ledger_id IN (SELECT id FROM ledgers WHERE currency_id=?)").bind(id).fetch_one(&self.pool).await?;
                let old: i64 = sqlx::query_scalar("SELECT decimals FROM currencies WHERE id=?")
                    .bind(id)
                    .fetch_one(&self.pool)
                    .await?;
                if used > 0 && old != c.decimals {
                    return invalid(
                        "Decimal places cannot change once the currency has transactions",
                    );
                }
                sqlx::query("UPDATE currencies SET symbol=?,name=?,decimals=? WHERE id=?")
                    .bind(&symbol)
                    .bind(&c.name)
                    .bind(c.decimals)
                    .bind(id)
                    .execute(&self.pool)
                    .await
                    .map_err(dup)?;
                id
            }
            None => sqlx::query("INSERT INTO currencies (symbol,name,decimals) VALUES (?,?,?)")
                .bind(&symbol)
                .bind(&c.name)
                .bind(c.decimals)
                .execute(&self.pool)
                .await
                .map_err(dup)?
                .last_insert_rowid(),
        };
        self.audit("save", "currency", Some(id), &symbol).await?;
        Ok(id)
    }

    pub async fn exchange_rates(&self, currency_id: i64) -> Result<Vec<ExchangeRate>> {
        self.require_login()?;
        Ok(sqlx::query_as("SELECT currency_id,date,rate_e4 FROM exchange_rates WHERE currency_id=? ORDER BY date DESC").bind(currency_id).fetch_all(&self.pool).await?)
    }

    pub async fn save_exchange_rate(&self, r: ExchangeRate) -> Result<()> {
        self.require(Perm::Masters)?;
        check_date(&r.date)?;
        if r.rate_e4 <= 0 {
            return invalid("Exchange rate must be positive");
        }
        sqlx::query("INSERT INTO exchange_rates (currency_id,date,rate_e4) VALUES (?,?,?) ON CONFLICT(currency_id,date) DO UPDATE SET rate_e4=excluded.rate_e4")
            .bind(r.currency_id).bind(&r.date).bind(r.rate_e4).execute(&self.pool).await?;
        self.audit(
            "save",
            "exchange rate",
            Some(r.currency_id),
            &format!("{} {}", r.date, r.rate_e4),
        )
        .await
    }

    /// Latest rate on or before `date`.
    pub async fn rate_on(&self, currency_id: i64, date: &str) -> Result<Option<i64>> {
        self.require_login()?;
        Ok(sqlx::query_scalar("SELECT rate_e4 FROM exchange_rates WHERE currency_id=? AND date<=? ORDER BY date DESC LIMIT 1").bind(currency_id).bind(date).fetch_optional(&self.pool).await?)
    }

    /// Every line on a foreign-currency ledger needs a foreign amount and rate whose conversion
    /// equals the base amount exactly; other ledgers must not carry foreign amounts.
    pub(crate) async fn check_forex(
        &self,
        lines: &[techomato_engine::voucher::Line],
        forex: &[LineForex],
    ) -> Result<()> {
        let ledgers = self.ledgers().await?;
        let currencies = self.currencies().await?;
        for (i, l) in lines.iter().enumerate() {
            let led = ledgers.iter().find(|x| x.id == l.ledger_id);
            let cur = led
                .and_then(|x| x.currency_id)
                .and_then(|c| currencies.iter().find(|k| k.id == Some(c)));
            let fx = forex.iter().find(|f| f.line == i);
            match (cur, fx) {
                (Some(c), Some(f)) => {
                    if f.rate_e4 <= 0 || f.amount == 0 || (f.amount > 0) != (l.amount > 0) {
                        return invalid(format!("Line {}: foreign amount and rate must be positive and on the same Dr/Cr side", i + 1));
                    }
                    let want = to_base_paise(f.amount, f.rate_e4, c.decimals as u32);
                    if want != l.amount {
                        return invalid(format!(
                            "Line {}: {} {} at that rate is {} paise, but the line is {}",
                            i + 1,
                            f.amount,
                            c.symbol,
                            want,
                            l.amount
                        ));
                    }
                }
                (Some(c), None) => {
                    return invalid(format!(
                        "Line {}: ledger {} is in {}; enter the foreign amount and rate",
                        i + 1,
                        led.map(|x| x.name.as_str()).unwrap_or(""),
                        c.symbol
                    ))
                }
                (None, Some(_)) => {
                    return invalid(format!(
                    "Line {}: foreign amount given for a ledger that is not in a foreign currency",
                    i + 1
                ))
                }
                (None, None) => {}
            }
        }
        if forex.iter().any(|f| f.line >= lines.len()) {
            return invalid("Foreign amount refers to a line that does not exist");
        }
        Ok(())
    }

    pub async fn forex_amounts(&self, voucher_id: i64) -> Result<Vec<LineForex>> {
        self.require_any(&[Perm::VoucherCreate, Perm::VoucherAlter, Perm::Reports])?;
        Ok(sqlx::query_as::<_, (i64, i64, i64)>("SELECT line_no,forex_amount,rate_e4 FROM journal_lines WHERE voucher_id=? AND forex_amount IS NOT NULL ORDER BY line_no")
            .bind(voucher_id).fetch_all(&self.pool).await?
            .into_iter().map(|(l, a, r)| LineForex { line: l as usize, amount: a, rate_e4: r }).collect())
    }

    /// Foreign-currency ledgers at `as_of`: foreign balance, book value, and what it is worth at
    /// the latest rate. A report only — post the difference with a journal if you want it in the books.
    pub async fn forex_position(&self, as_of: &str) -> Result<Vec<ForexRow>> {
        self.require(Perm::Reports)?;
        check_date(as_of)?;
        let rows: Vec<(i64, String, String, i64, i64, i64)> = sqlx::query_as(
            "SELECT l.id, l.name, c.symbol, c.decimals,
               COALESCE((SELECT SUM(j.forex_amount) FROM journal_lines j JOIN vouchers v ON v.id=j.voucher_id
                         WHERE j.ledger_id=l.id AND v.cancelled=0 AND v.in_books=1 AND v.date<=?1),0),
               COALESCE((SELECT SUM(j.amount) FROM journal_lines j JOIN vouchers v ON v.id=j.voucher_id
                         WHERE j.ledger_id=l.id AND v.cancelled=0 AND v.in_books=1 AND v.date<=?1),0)
             FROM ledgers l JOIN currencies c ON c.id=l.currency_id ORDER BY l.name",
        ).bind(as_of).fetch_all(&self.pool).await?;
        let mut out = vec![];
        for (id, ledger, symbol, decimals, fc, inr) in rows {
            let cid: i64 = sqlx::query_scalar("SELECT currency_id FROM ledgers WHERE id=?")
                .bind(id)
                .fetch_one(&self.pool)
                .await?;
            let rate = self.rate_on(cid, as_of).await?;
            let revalued = rate.map(|r| to_base_paise(fc, r, decimals as u32));
            out.push(ForexRow {
                ledger,
                symbol,
                fc_balance: fc,
                book_inr: inr,
                rate_e4: rate,
                revalued_inr: revalued,
                difference: revalued.map(|v| v - inr),
            });
        }
        Ok(out)
    }
}
