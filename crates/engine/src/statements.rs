//! Financial statements computed from ledger balances.
//! Input balances come straight from posted journal lines, so every statement is
//! reproducible from the journal.
use crate::money::Paise;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Nature {
    Assets,
    Liabilities,
    Income,
    Expenses,
}

impl Nature {
    pub fn parse(s: &str) -> Option<Nature> {
        match s {
            "Assets" => Some(Nature::Assets),
            "Liabilities" => Some(Nature::Liabilities),
            "Income" => Some(Nature::Income),
            "Expenses" => Some(Nature::Expenses),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Nature::Assets => "Assets",
            Nature::Liabilities => "Liabilities",
            Nature::Income => "Income",
            Nature::Expenses => "Expenses",
        }
    }
    pub fn is_revenue(self) -> bool {
        matches!(self, Nature::Income | Nature::Expenses)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Group {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
    pub nature: Nature,
    /// Direct (trading) groups: affect gross profit.
    pub affects_gross_profit: bool,
}

/// A ledger's balance over a period. All signed: + Debit / - Credit, except
/// `debit` and `credit` which are positive period movement totals.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bal {
    pub opening: Paise,
    pub debit: Paise,
    pub credit: Paise,
    pub closing: Paise,
}

impl Bal {
    fn add(&mut self, o: &Bal) {
        self.opening += o.opening;
        self.debit += o.debit;
        self.credit += o.credit;
        self.closing += o.closing;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerBal {
    pub id: i64,
    pub group_id: i64,
    pub name: String,
    pub bal: Bal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Row {
    pub kind: &'static str, // "group" | "ledger"
    pub id: i64,
    pub name: String,
    pub bal: Bal,
}

struct Index<'a> {
    groups: HashMap<i64, &'a Group>,
    totals: HashMap<i64, Bal>,
}

fn index<'a>(groups: &'a [Group], ledgers: &[LedgerBal]) -> Index<'a> {
    let gmap: HashMap<i64, &Group> = groups.iter().map(|g| (g.id, g)).collect();
    let mut totals: HashMap<i64, Bal> = HashMap::new();
    for l in ledgers {
        let mut gid = Some(l.group_id);
        let mut guard = 0;
        while let Some(id) = gid {
            totals.entry(id).or_default().add(&l.bal);
            gid = gmap.get(&id).and_then(|g| g.parent_id);
            guard += 1;
            assert!(guard < 1000, "group hierarchy cycle at group {id}");
        }
    }
    Index {
        groups: gmap,
        totals,
    }
}

fn primary_of(ix: &Index, mut gid: i64) -> i64 {
    while let Some(p) = ix.groups.get(&gid).and_then(|g| g.parent_id) {
        gid = p;
    }
    gid
}

/// Direct children of `parent` (None = primary groups): sub-groups then ledgers.
/// Trial Balance is `summary(.., None)`; Group Summary drills into one group.
pub fn summary(groups: &[Group], ledgers: &[LedgerBal], parent: Option<i64>) -> Vec<Row> {
    let ix = index(groups, ledgers);
    let mut rows: Vec<Row> = groups
        .iter()
        .filter(|g| g.parent_id == parent)
        .map(|g| Row {
            kind: "group",
            id: g.id,
            name: g.name.clone(),
            bal: ix.totals.get(&g.id).cloned().unwrap_or_default(),
        })
        .collect();
    if let Some(p) = parent {
        rows.extend(ledgers.iter().filter(|l| l.group_id == p).map(|l| Row {
            kind: "ledger",
            id: l.id,
            name: l.name.clone(),
            bal: l.bal.clone(),
        }));
    }
    rows.retain(|r| r.bal != Bal::default());
    rows
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub group_id: Option<i64>,
    pub name: String,
    /// Positive on the side it is shown.
    pub amount: Paise,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfitAndLoss {
    pub trading_debit: Vec<Item>,
    pub trading_credit: Vec<Item>,
    pub gross_profit: Paise,
    pub indirect_debit: Vec<Item>,
    pub indirect_credit: Vec<Item>,
    pub net_profit: Paise,
}

/// Stock values supplied by the inventory module (periodic stock method).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stock {
    /// P&L: stock at the start of the period. Balance Sheet: stock at books beginning.
    pub opening: Paise,
    /// Stock at the end of the period.
    pub closing: Paise,
}

/// Profit & Loss for the period, from period movements of revenue groups, with opening
/// stock on the debit and closing stock on the credit side of the trading account.
pub fn profit_and_loss(groups: &[Group], ledgers: &[LedgerBal], stock: Stock) -> ProfitAndLoss {
    let ix = index(groups, ledgers);
    let mut pl = ProfitAndLoss {
        trading_debit: vec![],
        trading_credit: vec![],
        gross_profit: 0,
        indirect_debit: vec![],
        indirect_credit: vec![],
        net_profit: 0,
    };
    for g in groups
        .iter()
        .filter(|g| g.parent_id.is_none() && g.nature.is_revenue())
    {
        let b = ix.totals.get(&g.id).cloned().unwrap_or_default();
        let movement = b.debit - b.credit; // + = expense-like
        if movement == 0 {
            continue;
        }
        // Shown on the debit side when it has a debit movement, else credit side.
        let (side_dr, amount) = if movement > 0 {
            (true, movement)
        } else {
            (false, -movement)
        };
        let item = Item {
            group_id: Some(g.id),
            name: g.name.clone(),
            amount,
        };
        match (g.affects_gross_profit, side_dr) {
            (true, true) => pl.trading_debit.push(item),
            (true, false) => pl.trading_credit.push(item),
            (false, true) => pl.indirect_debit.push(item),
            (false, false) => pl.indirect_credit.push(item),
        }
    }
    if stock.opening != 0 {
        pl.trading_debit.insert(
            0,
            Item {
                group_id: None,
                name: "Opening Stock".into(),
                amount: stock.opening,
            },
        );
    }
    if stock.closing != 0 {
        pl.trading_credit.push(Item {
            group_id: None,
            name: "Closing Stock".into(),
            amount: stock.closing,
        });
    }
    let sum = |v: &Vec<Item>| v.iter().map(|i| i.amount).sum::<Paise>();
    pl.gross_profit = sum(&pl.trading_credit) - sum(&pl.trading_debit);
    pl.net_profit = pl.gross_profit + sum(&pl.indirect_credit) - sum(&pl.indirect_debit);
    pl
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BalanceSheet {
    pub liabilities: Vec<Item>,
    pub assets: Vec<Item>,
    pub total_liabilities: Paise,
    pub total_assets: Paise,
}

/// Balance Sheet as at the period end (closing balances).
/// Accumulated profit appears as "Profit & Loss A/c"; any imbalance in opening
/// balances is shown explicitly rather than hidden.
/// `stock.opening` is the stock at books beginning (part of opening balances).
pub fn balance_sheet(
    groups: &[Group],
    ledgers: &[LedgerBal],
    stock: Stock,
    brought_forward: Paise,
) -> BalanceSheet {
    let ix = index(groups, ledgers);
    let mut bs = BalanceSheet {
        liabilities: vec![],
        assets: vec![],
        total_liabilities: 0,
        total_assets: 0,
    };
    // Accumulated profit includes the change in stock since books beginning.
    // `brought_forward` is the net Dr balance of income/expense ledgers from earlier financial
    // years: those ledgers start each year at nil, so their past results are passed in here.
    let mut profit: Paise = stock.closing - stock.opening - brought_forward;
    for g in groups.iter().filter(|g| g.parent_id.is_none()) {
        let closing = ix.totals.get(&g.id).map(|b| b.closing).unwrap_or(0);
        match g.nature {
            Nature::Income | Nature::Expenses => profit -= closing,
            _ if closing == 0 => {}
            Nature::Assets => bs.assets.push(Item {
                group_id: Some(g.id),
                name: g.name.clone(),
                amount: closing,
            }),
            Nature::Liabilities => bs.liabilities.push(Item {
                group_id: Some(g.id),
                name: g.name.clone(),
                amount: -closing,
            }),
        }
    }
    if stock.closing != 0 {
        bs.assets.push(Item {
            group_id: None,
            name: "Closing Stock".into(),
            amount: stock.closing,
        });
    }
    if profit != 0 {
        bs.liabilities.push(Item {
            group_id: None,
            name: "Profit & Loss A/c".into(),
            amount: profit,
        });
    }
    // Ledger openings plus opening stock must net to zero; any difference is shown.
    let diff: Paise =
        ledgers.iter().map(|l| l.bal.closing).sum::<Paise>() + brought_forward + stock.opening;
    if diff != 0 {
        bs.liabilities.push(Item {
            group_id: None,
            name: "Difference in opening balances".into(),
            amount: diff,
        });
    }
    bs.total_liabilities = bs.liabilities.iter().map(|i| i.amount).sum();
    bs.total_assets = bs.assets.iter().map(|i| i.amount).sum();
    bs
}

/// Nature of the primary group that `group_id` rolls up to.
pub fn primary_nature(groups: &[Group], group_id: i64) -> Option<Nature> {
    let ix = index(groups, &[]);
    ix.groups.get(&primary_of(&ix, group_id)).map(|g| g.nature)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(id: i64, parent: Option<i64>, name: &str, nature: Nature, gp: bool) -> Group {
        Group {
            id,
            parent_id: parent,
            name: name.into(),
            nature,
            affects_gross_profit: gp,
        }
    }
    fn l(id: i64, group: i64, opening: Paise, debit: Paise, credit: Paise) -> LedgerBal {
        LedgerBal {
            id,
            group_id: group,
            name: format!("L{id}"),
            bal: Bal {
                opening,
                debit,
                credit,
                closing: opening + debit - credit,
            },
        }
    }

    fn fixture() -> (Vec<Group>, Vec<LedgerBal>) {
        let groups = vec![
            g(1, None, "Capital Account", Nature::Liabilities, false),
            g(2, None, "Current Assets", Nature::Assets, false),
            g(3, Some(2), "Cash-in-Hand", Nature::Assets, false),
            g(4, None, "Sales Accounts", Nature::Income, true),
            g(5, None, "Purchase Accounts", Nature::Expenses, true),
            g(6, None, "Indirect Expenses", Nature::Expenses, false),
        ];
        // Capital 10000 Cr opening, cash 10000 Dr opening.
        // Purchases 4000 cash, sales 7000 cash, rent 1000 cash.
        let ledgers = vec![
            l(1, 1, -1_000_000, 0, 0),
            l(2, 3, 1_000_000, 700_000, 500_000),
            l(3, 4, 0, 0, 700_000),
            l(4, 5, 0, 400_000, 0),
            l(5, 6, 0, 100_000, 0),
        ];
        (groups, ledgers)
    }

    #[test]
    fn trial_balance_totals_tie() {
        let (gs, ls) = fixture();
        let rows = summary(&gs, &ls, None);
        let closing: Paise = rows.iter().map(|r| r.bal.closing).sum();
        let dr: Paise = rows.iter().map(|r| r.bal.debit).sum();
        let cr: Paise = rows.iter().map(|r| r.bal.credit).sum();
        assert_eq!(closing, 0);
        assert_eq!(dr, cr);
        let ca = rows.iter().find(|r| r.name == "Current Assets").unwrap();
        assert_eq!(ca.bal.closing, 1_200_000);
        let drill = summary(&gs, &ls, Some(3));
        assert_eq!(drill.len(), 1);
        assert_eq!(drill[0].kind, "ledger");
    }

    #[test]
    fn profit_and_loss_gross_and_net() {
        let (gs, ls) = fixture();
        let pl = profit_and_loss(&gs, &ls, Stock::default());
        assert_eq!(pl.gross_profit, 300_000);
        assert_eq!(pl.net_profit, 200_000);
    }

    #[test]
    fn balance_sheet_balances() {
        let (gs, ls) = fixture();
        let bs = balance_sheet(&gs, &ls, Stock::default(), 0);
        assert_eq!(bs.total_assets, 1_200_000);
        assert_eq!(bs.total_liabilities, bs.total_assets);
        assert!(bs
            .liabilities
            .iter()
            .any(|i| i.name == "Profit & Loss A/c" && i.amount == 200_000));
    }

    #[test]
    fn opening_difference_is_reported_not_hidden() {
        let (gs, mut ls) = fixture();
        ls[1].bal.opening += 5_000;
        ls[1].bal.closing += 5_000;
        let bs = balance_sheet(&gs, &ls, Stock::default(), 0);
        assert_eq!(bs.total_liabilities, bs.total_assets);
        assert!(bs
            .liabilities
            .iter()
            .any(|i| i.name.starts_with("Difference") && i.amount == 5_000));
    }

    #[test]
    fn stock_flows_into_profit_and_balance_sheet() {
        let (gs, mut ls) = fixture();
        // Opening stock 2,000 at books beginning: owner capital covers it.
        ls[0].bal.opening -= 200_000;
        ls[0].bal.closing -= 200_000;
        let stock = Stock {
            opening: 200_000,
            closing: 350_000,
        };
        let pl = profit_and_loss(&gs, &ls, stock);
        assert_eq!(pl.trading_debit[0].name, "Opening Stock");
        assert_eq!(pl.gross_profit, 300_000 + 150_000);
        let bs = balance_sheet(&gs, &ls, stock, 0);
        assert!(bs
            .assets
            .iter()
            .any(|i| i.name == "Closing Stock" && i.amount == 350_000));
        assert!(!bs
            .liabilities
            .iter()
            .any(|i| i.name.starts_with("Difference")));
        assert_eq!(bs.total_assets, bs.total_liabilities);
    }

    #[test]
    fn primary_nature_walks_up() {
        let (gs, _) = fixture();
        assert_eq!(primary_nature(&gs, 3), Some(Nature::Assets));
    }

    #[test]
    fn earlier_years_profit_is_carried_into_the_balance_sheet() {
        // Year 2: the income/expense ledgers have been reset to this year only. Last year's
        // result (Cr 700 = profit) arrives as `brought_forward` and the sheet still balances.
        let (gs, mut ls) = fixture();
        let pl_ids: Vec<usize> = (0..ls.len())
            .filter(|&i| {
                matches!(
                    primary_nature(&gs, ls[i].group_id),
                    Some(Nature::Income | Nature::Expenses)
                )
            })
            .collect();
        let prior: Paise = pl_ids.iter().map(|&i| ls[i].bal.closing).sum();
        for &i in &pl_ids {
            ls[i].bal = Bal::default();
        }
        let bs = balance_sheet(&gs, &ls, Stock::default(), prior);
        assert_eq!(bs.total_assets, bs.total_liabilities);
        assert!(bs
            .liabilities
            .iter()
            .any(|i| i.name == "Profit & Loss A/c" && i.amount == 200_000));
        assert!(!bs
            .liabilities
            .iter()
            .any(|i| i.name.starts_with("Difference")));
    }
}
