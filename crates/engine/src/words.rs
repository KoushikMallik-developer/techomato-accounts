//! Amount in words, Indian numbering (lakh/crore), for invoices and cheques.

const ONES: [&str; 20] = [
    "",
    "One",
    "Two",
    "Three",
    "Four",
    "Five",
    "Six",
    "Seven",
    "Eight",
    "Nine",
    "Ten",
    "Eleven",
    "Twelve",
    "Thirteen",
    "Fourteen",
    "Fifteen",
    "Sixteen",
    "Seventeen",
    "Eighteen",
    "Nineteen",
];
const TENS: [&str; 10] = [
    "", "", "Twenty", "Thirty", "Forty", "Fifty", "Sixty", "Seventy", "Eighty", "Ninety",
];

fn below_100(n: u64) -> String {
    if n < 20 {
        ONES[n as usize].to_string()
    } else {
        format!("{} {}", TENS[(n / 10) as usize], ONES[(n % 10) as usize])
            .trim()
            .to_string()
    }
}

fn below_1000(n: u64) -> String {
    match (n / 100, n % 100) {
        (0, r) => below_100(r),
        (h, 0) => format!("{} Hundred", ONES[h as usize]),
        (h, r) => format!("{} Hundred {}", ONES[h as usize], below_100(r)),
    }
}

fn rupee_words(mut n: u64) -> String {
    if n == 0 {
        return "Zero".into();
    }
    let mut parts = vec![];
    for (div, name) in [(10_000_000, "Crore"), (100_000, "Lakh"), (1000, "Thousand")] {
        if n >= div {
            // Crores may exceed 99; recurse so 100 crore reads "One Hundred Crore".
            let q = n / div;
            parts.push(format!(
                "{} {name}",
                if name == "Crore" {
                    rupee_words(q)
                } else {
                    below_100(q)
                }
            ));
            n %= div;
        }
    }
    if n > 0 {
        parts.push(below_1000(n));
    }
    parts.join(" ")
}

/// "Rupees One Hundred Twenty Three and Fifty Paise Only". Negative amounts use their magnitude.
pub fn amount_in_words(paise: i64) -> String {
    let p = paise.unsigned_abs();
    let (r, ps) = (p / 100, p % 100);
    match (r, ps) {
        (0, 0) => "Rupees Zero Only".into(),
        (r, 0) => format!("Rupees {} Only", rupee_words(r)),
        (0, ps) => format!("{} Paise Only", below_100(ps)),
        (r, ps) => format!("Rupees {} and {} Paise Only", rupee_words(r), below_100(ps)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indian_grouping() {
        assert_eq!(
            amount_in_words(12_345_650),
            "Rupees One Lakh Twenty Three Thousand Four Hundred Fifty Six and Fifty Paise Only"
        );
        assert_eq!(amount_in_words(10_000_000_000), "Rupees Ten Crore Only");
        assert_eq!(
            amount_in_words(100_000_000_000),
            "Rupees One Hundred Crore Only"
        );
        assert_eq!(amount_in_words(0), "Rupees Zero Only");
        assert_eq!(amount_in_words(5), "Five Paise Only");
        assert_eq!(
            amount_in_words(110_000),
            "Rupees One Thousand One Hundred Only"
        );
    }
}
