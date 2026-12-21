//! An account's own rules, akhuzan.rules/1 (spec/rules.md): what it does not want to see
//! and the standard it holds sellers and buying agents to. Plain settings, never code: a
//! rule set is a small JSON document that can be exported, shared and taken up by another
//! account as it stands.
//!
//! The pages apply them (web/base.js); the server keeps an account's set with its records
//! and checks that a set it is given is well formed.

use serde::{Deserialize, Serialize};

pub const FORMAT: &str = "akhuzan.rules/1";

const NAME_MAX: usize = 40;
const SELLERS_MAX: usize = 200;
const CATEGORIES_MAX: usize = 100;
const CHAINS_MAX: usize = 20;
const AMOUNT_MAX: f64 = 1e9;
const COUNT_MAX: u32 = 1_000_000;
const DAYS_MAX: u32 = 36_500;
const ASSURANCES: [&str; 4] = ["verifiable", "recorded", "sourced", "own"];

/// What the account does not want among the items.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct ItemRules {
    /// Seller keys or shop accounts whose items are left out.
    pub hide_sellers: Vec<String>,
    /// Categories (`id`) or sub-categories (`id/sub`) left out.
    pub hide_categories: Vec<String>,
    /// Only items offered on one of these chains; empty for any.
    pub chains: Vec<u64>,
    /// `physical`, `digital`, or empty for either.
    pub delivery: String,
    /// The highest price in USDC; 0 for none.
    pub price_max: f64,
    /// Only items whose source is of one of these kinds; empty for any.
    pub assurance: Vec<String>,
}

/// The standard a seller has to meet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Standard {
    /// The least deposit, in USDC, on any of the chains the seller sells on.
    pub deposit_min: f64,
    pub completed_min: u32,
    /// No dispute on record.
    pub no_disputes: bool,
    /// Selling for at least this many days.
    pub since_days: u32,
    /// The shop is bound to an account.
    pub bound: bool,
    /// What happens to a seller's items when it falls short: `mark` them, or `hide` them.
    pub on_fail: String,
}

/// The same for buying agents.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct AgentRules {
    /// Agents' accounts left out.
    pub hide: Vec<String>,
    pub deposit_min: f64,
    pub completed_min: u32,
    /// The most disputes; -1 for any number.
    pub disputes_max: i32,
    pub since_days: u32,
    pub on_fail: String,
}

impl Default for AgentRules {
    fn default() -> AgentRules {
        AgentRules {
            hide: Vec::new(),
            deposit_min: 0.0,
            completed_min: 0,
            disputes_max: -1,
            since_days: 0,
            on_fail: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Rules {
    pub format: String,
    pub name: String,
    pub items: ItemRules,
    pub standard: Standard,
    pub agents: AgentRules,
}

fn addresses(list: Vec<String>, what: &str) -> Result<Vec<String>, String> {
    if list.len() > SELLERS_MAX {
        return Err(format!("{what} holds at most {SELLERS_MAX} addresses"));
    }
    let mut out: Vec<String> = Vec::with_capacity(list.len());
    for a in list {
        let a = crate::eth::parse_address(&a).ok_or_else(|| format!("{what}: an address must be 0x and 40 hexadecimal digits"))?;
        if !out.contains(&a) {
            out.push(a);
        }
    }
    Ok(out)
}

fn amount(v: f64, what: &str) -> Result<f64, String> {
    if v.is_finite() && (0.0..=AMOUNT_MAX).contains(&v) {
        Ok(v)
    } else {
        Err(format!("{what} is an amount from 0 to {AMOUNT_MAX}"))
    }
}

fn on_fail(v: String, what: &str) -> Result<String, String> {
    match v.as_str() {
        "" | "mark" => Ok("mark".into()),
        "hide" => Ok("hide".into()),
        _ => Err(format!("{what} is mark or hide")),
    }
}

fn label(s: &str) -> bool {
    !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

impl Rules {
    /// The set in its checked, canonical form, or what is wrong with it.
    pub fn check(self) -> Result<Rules, String> {
        if self.format != FORMAT {
            return Err(format!("format must be {FORMAT}"));
        }
        let name = self.name.trim().to_string();
        if name.chars().count() > NAME_MAX || name.chars().any(char::is_control) {
            return Err(format!("name is at most {NAME_MAX} characters"));
        }
        let i = self.items;
        if i.hide_categories.len() > CATEGORIES_MAX || !i.hide_categories.iter().all(|c| c.split('/').count() <= 2 && c.split('/').all(label)) {
            return Err(format!("hideCategories holds at most {CATEGORIES_MAX} category or category/sub ids"));
        }
        if i.chains.len() > CHAINS_MAX {
            return Err(format!("chains holds at most {CHAINS_MAX} chain ids"));
        }
        if !matches!(i.delivery.as_str(), "" | "physical" | "digital") {
            return Err("delivery is physical, digital or empty".into());
        }
        if !i.assurance.iter().all(|a| ASSURANCES.contains(&a.as_str())) {
            return Err("assurance holds verifiable, recorded, sourced or own".into());
        }
        let dedup = |v: Vec<String>| {
            v.into_iter().fold(Vec::new(), |mut o: Vec<String>, x| {
                if !o.contains(&x) {
                    o.push(x);
                }
                o
            })
        };
        let mut chains = i.chains;
        chains.sort_unstable();
        chains.dedup();
        let (s, a) = (self.standard, self.agents);
        if s.completed_min > COUNT_MAX || a.completed_min > COUNT_MAX || s.since_days > DAYS_MAX || a.since_days > DAYS_MAX {
            return Err("a count or a number of days is out of range".into());
        }
        if a.disputes_max < -1 || a.disputes_max > COUNT_MAX as i32 {
            return Err("disputesMax is -1 for any number, or a count".into());
        }
        Ok(Rules {
            format: FORMAT.into(),
            name,
            items: ItemRules {
                hide_sellers: addresses(i.hide_sellers, "hideSellers")?,
                hide_categories: dedup(i.hide_categories),
                chains,
                delivery: i.delivery,
                price_max: amount(i.price_max, "priceMax")?,
                assurance: dedup(i.assurance),
            },
            standard: Standard {
                deposit_min: amount(s.deposit_min, "standard.depositMin")?,
                completed_min: s.completed_min,
                no_disputes: s.no_disputes,
                since_days: s.since_days,
                bound: s.bound,
                on_fail: on_fail(s.on_fail, "standard.onFail")?,
            },
            agents: AgentRules {
                hide: addresses(a.hide, "agents.hide")?,
                deposit_min: amount(a.deposit_min, "agents.depositMin")?,
                completed_min: a.completed_min,
                disputes_max: a.disputes_max,
                since_days: a.since_days,
                on_fail: on_fail(a.on_fail, "agents.onFail")?,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parse(v: serde_json::Value) -> Result<Rules, String> {
        serde_json::from_value::<Rules>(v).map_err(|e| e.to_string())?.check()
    }

    #[test]
    fn a_set_is_checked_and_made_canonical() {
        let r = parse(json!({
            "format": "akhuzan.rules/1", "name": "  careful  ",
            "items": {"hideSellers": ["0xABCDEFabcdefABCDEFabcdefABCDEFabcdefABCD", "0xabcdefabcdefabcdefabcdefabcdefabcdefabcd"], "hideCategories": ["food", "apparel/shoes", "food"], "chains": [8453, 10, 8453], "priceMax": 100.5, "assurance": ["verifiable"]},
            "standard": {"depositMin": 500, "completedMin": 3, "noDisputes": true},
            "agents": {"hide": [], "disputesMax": 0, "onFail": "hide"}
        }))
        .unwrap();
        assert_eq!(r.name, "careful");
        assert_eq!(r.items.hide_sellers, vec!["0xabcdefabcdefabcdefabcdefabcdefabcdefabcd"]);
        assert_eq!(r.items.hide_categories, vec!["food", "apparel/shoes"]);
        assert_eq!(r.items.chains, vec![10, 8453]);
        assert_eq!(
            (r.standard.on_fail.as_str(), r.agents.on_fail.as_str(), r.agents.disputes_max),
            ("mark", "hide", 0)
        );
        // What comes out goes back in unchanged.
        assert_eq!(parse(serde_json::to_value(&r).unwrap()).unwrap(), r);
        // The least a set can be.
        let empty = parse(json!({"format": "akhuzan.rules/1"})).unwrap();
        assert_eq!(
            (empty.agents.disputes_max, empty.items.price_max, empty.standard.on_fail.as_str()),
            (-1, 0.0, "mark")
        );
    }

    #[test]
    fn a_malformed_set_is_refused() {
        for bad in [
            json!({"format": "akhuzan.rules/2"}),
            json!({"format": "akhuzan.rules/1", "code": "function(){}"}),
            json!({"format": "akhuzan.rules/1", "items": {"hideSellers": ["0x12"]}}),
            json!({"format": "akhuzan.rules/1", "items": {"hideCategories": ["a/b/c"]}}),
            json!({"format": "akhuzan.rules/1", "items": {"hideCategories": ["Food!"]}}),
            json!({"format": "akhuzan.rules/1", "items": {"delivery": "pigeon"}}),
            json!({"format": "akhuzan.rules/1", "items": {"priceMax": -1}}),
            json!({"format": "akhuzan.rules/1", "items": {"assurance": ["trusted"]}}),
            json!({"format": "akhuzan.rules/1", "standard": {"onFail": "delete"}}),
            json!({"format": "akhuzan.rules/1", "agents": {"disputesMax": -2}}),
            json!({"format": "akhuzan.rules/1", "name": "x".repeat(41)}),
        ] {
            assert!(parse(bad.clone()).is_err(), "{bad}");
        }
    }
}
