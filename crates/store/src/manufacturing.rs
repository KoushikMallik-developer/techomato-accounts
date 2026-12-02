//! Manufacturing: a bill of material per finished item, and production that posts a Stock Journal
//! (components out at their current average cost, finished goods in at the total cost).
use crate::payroll::ratio;
use crate::{invalid, Company, Perm, Result, StockLine, VoucherInput};
use serde::{Deserialize, Serialize};
use techomato_engine::inventory::line_amount;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BomComponent {
    pub item_id: i64,
    pub qty: i64,
}

#[derive(Debug, Serialize)]
pub struct Bom {
    pub finished_item_id: i64,
    pub output_qty: i64,
    pub components: Vec<BomComponent>,
}

impl Company {
    pub async fn boms(&self) -> Result<Vec<Bom>> {
        self.require(Perm::Reports)?;
        let heads: Vec<(i64, i64)> = sqlx::query_as(
            "SELECT finished_item_id,output_qty FROM boms ORDER BY finished_item_id",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut out = vec![];
        for (finished_item_id, output_qty) in heads {
            let rows: Vec<(i64, i64)> = sqlx::query_as(
                "SELECT item_id,qty FROM bom_components WHERE finished_item_id=? ORDER BY item_id",
            )
            .bind(finished_item_id)
            .fetch_all(&self.pool)
            .await?;
            let components = rows
                .into_iter()
                .map(|(item_id, qty)| BomComponent { item_id, qty })
                .collect();
            out.push(Bom {
                finished_item_id,
                output_qty,
                components,
            });
        }
        Ok(out)
    }

    /// Create or replace the recipe for `finished`.
    pub async fn save_bom(
        &self,
        finished: i64,
        output_qty: i64,
        components: &[BomComponent],
    ) -> Result<()> {
        self.require(Perm::Masters)?;
        if output_qty <= 0 {
            return invalid("Output quantity must be positive");
        }
        if components.is_empty() {
            return invalid("A bill of material needs at least one component");
        }
        let items = self.stock_items().await?;
        if !items.iter().any(|i| i.id == finished) {
            return invalid("Finished item not found");
        }
        for (n, c) in components.iter().enumerate() {
            if !items.iter().any(|i| i.id == c.item_id) {
                return invalid("Component item not found");
            }
            if c.item_id == finished {
                return invalid("An item cannot be a component of itself");
            }
            if c.qty <= 0 {
                return invalid("Component quantities must be positive");
            }
            if components[..n].iter().any(|p| p.item_id == c.item_id) {
                return invalid("A component is listed twice");
            }
        }
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM boms WHERE finished_item_id=?")
            .bind(finished)
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO boms (finished_item_id,output_qty) VALUES (?,?)")
            .bind(finished)
            .bind(output_qty)
            .execute(&mut *tx)
            .await?;
        for c in components {
            sqlx::query("INSERT INTO bom_components (finished_item_id,item_id,qty) VALUES (?,?,?)")
                .bind(finished)
                .bind(c.item_id)
                .bind(c.qty)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        self.audit("save", "bom", Some(finished), "").await
    }

    pub async fn delete_bom(&self, finished: i64) -> Result<()> {
        self.require(Perm::Masters)?;
        sqlx::query("DELETE FROM boms WHERE finished_item_id=?")
            .bind(finished)
            .execute(&self.pool)
            .await?;
        self.audit("delete", "bom", Some(finished), "").await
    }

    /// Produce `qty` of `finished` into `godown` on `date`, consuming components pro rata from the same godown.
    /// Components are valued at their average cost on that date; the finished goods carry the total cost.
    pub async fn produce(&self, finished: i64, qty: i64, date: &str, godown: i64) -> Result<i64> {
        self.require(Perm::VoucherCreate)?;
        if qty <= 0 {
            return invalid("Quantity produced must be positive");
        }
        let bom = self
            .boms()
            .await?
            .into_iter()
            .find(|b| b.finished_item_id == finished)
            .ok_or_else(|| crate::Error::Invalid("No bill of material for this item".into()))?;
        let val = self.valuations(date).await?;
        let items = self.stock_items().await?;
        let mut stock = vec![];
        let mut total = 0;
        for c in &bom.components {
            let name = &items
                .iter()
                .find(|i| i.id == c.item_id)
                .map(|i| i.name.clone())
                .unwrap_or_default();
            let need = ratio(c.qty, qty, bom.output_qty);
            if need == 0 {
                return invalid(format!("{name}: the quantity needed rounds to nothing"));
            }
            let v = val.get(&c.item_id).filter(|v| v.qty > 0);
            let Some(v) = v else {
                return invalid(format!("{name} has no stock to consume"));
            };
            let rate = ratio(v.value, 1000, v.qty); // paise per whole unit
            total += line_amount(need, rate);
            stock.push(StockLine {
                item_id: c.item_id,
                godown_id: godown,
                qty: -need,
                rate,
                ledger_id: None,
                gst_rate_bp: None,
            });
        }
        stock.push(StockLine {
            item_id: finished,
            godown_id: godown,
            qty,
            rate: ratio(total, 1000, qty),
            ledger_id: None,
            gst_rate_bp: None,
        });
        let sj: i64 = sqlx::query_scalar("SELECT id FROM voucher_types WHERE name='Stock Journal'")
            .fetch_one(&self.pool)
            .await?;
        let vid = self
            .save_voucher(VoucherInput {
                id: None,
                voucher_type_id: sj,
                number: String::new(),
                date: date.into(),
                reference: String::new(),
                narration: "Production".into(),
                lines: vec![],
                invoice: None,
                bills: vec![],
                stock,
                cost: vec![],
                forex: vec![],
                extra: Default::default(),
            })
            .await?;
        self.audit(
            "produce",
            "voucher",
            Some(vid),
            &format!("item {finished} qty {qty}"),
        )
        .await?;
        Ok(vid)
    }
}
