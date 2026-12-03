//! Profile queries: conditions turned into bound SQL filters and a random-start sampled scan.

use super::{rand_bytes, storage_error, Result, SearchIndex};
use dyapp_p2p_net::proto::{Condition, Op};
use dyapp_p2p_net::search_results::MAX_IN_VALUES;
use dyapp_profile::{
    scale, CareerAmbition, Drinking, EmploymentStatus, FinancialPhilosophy, FitnessLevel, Gender,
    MaritalStatus, Orientation, Pets, RelationshipGoal, RolePreference, Smoking, Tattoos, Zodiac,
};

/// Profile field number → column and whether it holds integers. Constant identifiers only.
const COLUMNS: &[(u32, &str, bool)] = &[
    (4, "country", false),
    (6, "income_from", true),
    (7, "income_to", true),
    (8, "has_kids", true),
    (9, "wants_more_kids", true),
    (RelationshipGoal::FIELD, "relationship_goal", true),
    (CareerAmbition::FIELD, "career_ambition", true),
    (Orientation::FIELD, "orientation", true),
    (RolePreference::FIELD, "role_preference", true),
    (Zodiac::FIELD, "zodiac", true),
    (FinancialPhilosophy::FIELD, "financial_philosophy", true),
    (EmploymentStatus::FIELD, "employment_status", true),
    (FitnessLevel::FIELD, "fitness_level", true),
    (20, "place", false),
    (21, "photo_count", true),
    (Gender::FIELD, "gender", true),
    (27, "education_level", true),
    (dyapp_profile::HEIGHT_FIELD, "height", true),
    (Smoking::FIELD, "smoking", true),
    (Drinking::FIELD, "drinking", true),
    (Tattoos::FIELD, "tattoos", true),
    (MaritalStatus::FIELD, "marital_status", true),
    (Pets::FIELD, "pets", true),
];
const INTERESTS: u32 = 19;
const ACTIVE_DAY: u32 = dyapp_p2p_net::search_results::ACTIVE_DAY;
/// Virtual condition: inclusive birth-date bounds at the query's UTC date.
pub const BIRTH_AGE: u32 = dyapp_p2p_net::search_results::BIRTH_AGE;
/// `eq` the searcher's gender: the profile seeks it.
const SEEKING_GENDERS: u32 = dyapp_p2p_net::search_results::SEEKING_GENDERS;
/// `eq` the searcher's age: the profile allows it.
const SEEKING_AGE: u32 = dyapp_p2p_net::search_results::SEEKING_AGE;
/// Profile field numbers a query may filter on, plus virtual fields.
pub const SEARCH_FIELDS: &[u32] = &[
    4,
    6,
    7,
    8,
    9,
    RelationshipGoal::FIELD,
    CareerAmbition::FIELD,
    Orientation::FIELD,
    RolePreference::FIELD,
    Zodiac::FIELD,
    FinancialPhilosophy::FIELD,
    EmploymentStatus::FIELD,
    FitnessLevel::FIELD,
    19,
    20,
    21,
    Gender::FIELD,
    27,
    dyapp_profile::HEIGHT_FIELD,
    Smoking::FIELD,
    Drinking::FIELD,
    Tattoos::FIELD,
    MaritalStatus::FIELD,
    Pets::FIELD,
    SEEKING_GENDERS,
    SEEKING_AGE,
    ACTIVE_DAY,
    BIRTH_AGE,
];

/// Result of a query.
#[derive(Debug)]
pub struct Found {
    /// Matching keys with their indexed versions.
    pub hits: Vec<([u8; 32], u64)>,
    /// Fields of the conditions that were applied.
    pub applied: Vec<u32>,
    /// Whether the scan stopped at its row limit before `limit` hits.
    pub partial: bool,
    /// Absent for legacy queries; empty for an exhausted paginated query.
    pub next_cursor: Option<Vec<u8>>,
}

/// A condition turned into SQL over the `p` alias, with its bound values.
struct Filter {
    field: u32,
    sql: String,
    values: Vec<rusqlite::types::Value>,
}

fn birth_age_filter(c: &Condition, op: Op) -> std::result::Result<Option<Filter>, ()> {
    use rusqlite::types::Value;
    if op == Op::Unspecified {
        return Ok(None);
    }
    let ([from, to], true) = (&c.ints[..], op == Op::Range && c.strings.is_empty()) else {
        return Err(());
    };
    if from >= to {
        return Err(());
    }
    Ok(Some(Filter {
        field: c.field,
        sql: "COALESCE(`p`.`birth_earliest` > ? AND `p`.`birth_latest` <= ?, 0)".into(),
        values: c.ints.iter().copied().map(Value::Integer).collect(),
    }))
}

fn seeking_age_filter(c: &Condition, op: Op) -> std::result::Result<Option<Filter>, ()> {
    use rusqlite::types::Value;
    if op == Op::Unspecified {
        return Ok(None);
    }
    let ([age], true) = (&c.ints[..], op == Op::Eq && c.strings.is_empty()) else {
        return Err(());
    };
    Ok(Some(Filter {
        field: c.field,
        sql: "COALESCE(`p`.`seeking_age_from` <= ? AND `p`.`seeking_age_to` >= ?, 0)".into(),
        values: vec![Value::Integer(*age), Value::Integer(*age)],
    }))
}

fn filter_target(
    column: &'static str,
    interests: bool,
    active: bool,
    seeking: bool,
) -> (String, &'static str) {
    let target = if interests {
        "EXISTS (SELECT 1 FROM `interest` AS `i` WHERE `i`.`key` = `p`.`key` AND `i`.`interest`"
            .to_string()
    } else if active {
        "EXISTS (SELECT 1 FROM `key` AS `k` WHERE `k`.`key` = `p`.`key` AND `k`.`heartbeat` / 86400"
            .to_string()
    } else if seeking {
        "EXISTS (SELECT 1 FROM `seeking_gender` AS `g` WHERE `g`.`key` = `p`.`key` AND `g`.`gender`"
            .to_string()
    } else {
        format!("`p`.`{column}`")
    };
    let close = if interests || active || seeking {
        ")"
    } else {
        ""
    };
    (target, close)
}

fn condition_values(
    c: &Condition,
    int: bool,
) -> std::result::Result<Vec<rusqlite::types::Value>, ()> {
    use rusqlite::types::Value;
    if int {
        if !c.strings.is_empty() {
            return Err(());
        }
        Ok(c.ints.iter().map(|v| Value::Integer(*v)).collect())
    } else {
        if !c.ints.is_empty() {
            return Err(());
        }
        Ok(c.strings.iter().map(|v| Value::Text(v.clone())).collect())
    }
}

/// `Ok(None)`: an unknown field or op, or `range` on a string field — skipped.
/// `Err(())`: a malformed condition — the query is `INVALID`.
fn filter(c: &Condition) -> std::result::Result<Option<Filter>, ()> {
    let op = Op::try_from(c.op).unwrap_or(Op::Unspecified);
    if c.field == BIRTH_AGE {
        return birth_age_filter(c, op);
    }
    if c.field == SEEKING_AGE {
        return seeking_age_filter(c, op);
    }
    let interests = c.field == INTERESTS;
    let active = c.field == ACTIVE_DAY;
    let seeking = c.field == SEEKING_GENDERS;
    let Some(&(_, column, int)) = COLUMNS
        .iter()
        .find(|(f, ..)| *f == c.field)
        .or(interests.then_some(&(INTERESTS, "", false)))
        .or(active.then_some(&(ACTIVE_DAY, "", true)))
        .or(seeking.then_some(&(SEEKING_GENDERS, "", true)))
    else {
        return Ok(None);
    };
    let values = condition_values(c, int)?;
    let n = values.len();
    if let Some(scale) = scale(c.field) {
        // No upper limit: a newer client may ask for a value this node does not know yet.
        if (op == Op::Range && !scale.ordered)
            || (op != Op::Unspecified && c.ints.iter().any(|&value| value < 1))
        {
            return Err(());
        }
    }
    let (target, close) = filter_target(column, interests, active, seeking);
    let sql = match op {
        Op::Unspecified => return Ok(None),
        Op::Range if !int => return Ok(None),
        Op::Eq if n == 1 => format!("{target} = ?{close}"),
        Op::In if (1..=MAX_IN_VALUES).contains(&n) => {
            format!("{target} IN ({}){close}", vec!["?"; n].join(", "))
        }
        Op::Range if n == 2 => match c.ints.as_slice() {
            [from, to] if from <= to => format!("{target} BETWEEN ? AND ?{close}"),
            _ => return Err(()),
        },
        _ => return Err(()),
    };
    Ok(Some(Filter {
        field: c.field,
        sql,
        values,
    }))
}

fn prepare_filters(conditions: &[Condition]) -> std::result::Result<Vec<Filter>, ()> {
    if conditions.len() > 32 {
        return Err(());
    }
    let mut seen = std::collections::HashSet::new();
    if !conditions.iter().all(|c| seen.insert(c.field)) {
        return Err(());
    }
    let mut filters = Vec::new();
    for condition in conditions {
        match filter(condition) {
            Ok(Some(filter)) => filters.push(filter),
            Ok(None) => {}
            Err(()) => return Err(()),
        }
    }
    Ok(filters)
}

type Hits = Vec<([u8; 32], u64)>;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct ScanPosition {
    rank: i64,
    key: [u8; 32],
}

impl ScanPosition {
    fn decode(bytes: &[u8]) -> Option<Self> {
        let rank = i64::from_be_bytes(bytes.get(..8)?.try_into().ok()?);
        let key = bytes.get(8..)?.try_into().ok()?;
        Some(Self { rank, key })
    }

    fn encode(self) -> Vec<u8> {
        let mut bytes = self.rank.to_be_bytes().to_vec();
        bytes.extend(self.key);
        bytes
    }
}

struct ScanPage {
    hits: Hits,
    scanned: u32,
    next: Option<ScanPosition>,
}
type Scope = (&'static str, Vec<rusqlite::types::Value>);

struct ScanPredicate {
    sql: String,
    values: Vec<rusqlite::types::Value>,
}

fn query_scopes(filters: &mut Vec<Filter>) -> (Vec<Scope>, ScanPredicate) {
    // Scopes: (country, place) pairs on the index prefix; the rest filters inside the scan.
    // Two `in` filters on country and place make at most 256 scoped statements;
    // the scan-row budget caps rows, while preparation remains bounded separately.
    let take = |field: u32, filters: &mut Vec<Filter>| {
        filters
            .iter()
            .position(|f| f.field == field)
            .map(|i| filters.remove(i).values)
    };
    let countries = take(4, filters);
    let places = if countries.is_some() {
        take(20, filters)
    } else {
        None
    };
    let mut scopes: Vec<Scope> = Vec::new();
    match (&countries, &places) {
        (Some(cs), Some(ps)) => {
            for c in cs {
                for p in ps {
                    scopes.push((
                        "`p`.`country` = ? AND `p`.`place` = ?",
                        vec![c.clone(), p.clone()],
                    ));
                }
            }
        }
        (Some(cs), None) => {
            for c in cs {
                scopes.push(("`p`.`country` = ?", vec![c.clone()]));
            }
        }
        _ => scopes.push(("1", vec![])),
    }
    let sql = if filters.is_empty() {
        "1".to_string()
    } else {
        filters
            .iter()
            .map(|f| f.sql.as_str())
            .collect::<Vec<_>>()
            .join(" AND ")
    };
    let values = filters.drain(..).flat_map(|f| f.values).collect();
    (scopes, ScanPredicate { sql, values })
}

struct Scan<'a> {
    db: &'a rusqlite::Connection,
    scopes: &'a [Scope],
    predicate: &'a ScanPredicate,
}

impl Scan<'_> {
    fn range(
        &self,
        lo: i64,
        hi: i64,
        after: Option<ScanPosition>,
        budget: u32,
        limit: usize,
    ) -> Result<ScanPage> {
        use rusqlite::types::Value;
        let after_clause = if after.is_some() {
            " AND (`p`.`r`, `p`.`key`) > (?, ?)"
        } else {
            ""
        };
        let mut statements = Vec::new();
        for (scope, _) in self.scopes {
            // sql-format: scopes and Filter.sql are static clauses; values bind separately.
            statements.push(
                self.db
                    .prepare(&format!(
                        "SELECT `p`.`key`, `p`.`version`, `p`.`r`, COALESCE(({}), 0) FROM `profile` AS `p`
                     WHERE {scope} AND `p`.`r` BETWEEN ? AND ?{after_clause}
                     ORDER BY `p`.`r`, `p`.`key` LIMIT ?",
                        self.predicate.sql
                    ))
                    .map_err(storage_error)?,
            );
        }
        // Predicate, scope, rank range, optional position and lookahead limit.
        let mut cursors = Vec::new();
        for (statement, (_, scope_values)) in statements.iter_mut().zip(self.scopes) {
            let mut values = self.predicate.values.clone();
            values.extend(scope_values.iter().cloned());
            values.extend([Value::Integer(lo), Value::Integer(hi)]);
            if let Some(after) = after {
                values.extend([Value::Integer(after.rank), Value::Blob(after.key.to_vec())]);
            }
            values.push(Value::Integer(i64::from(budget).saturating_add(1)));
            cursors.push(
                statement
                    .query(rusqlite::params_from_iter(values))
                    .map_err(storage_error)?,
            );
        }
        Self::merge(cursors, budget, limit)
    }

    fn merge(mut cursors: Vec<rusqlite::Rows<'_>>, budget: u32, limit: usize) -> Result<ScanPage> {
        let (mut hits, mut scanned) = (Vec::new(), 0u32);
        let mut last = None;
        let mut heads = Vec::new();
        for rows in &mut cursors {
            heads.push(next(rows)?);
        }
        // Merge the scopes by `r`.
        while hits.len() < limit && scanned < budget {
            let Some(i) = lowest_head(&heads) else {
                break;
            };
            let Some((key, version, rank, ok)) = heads.get_mut(i).and_then(Option::take) else {
                break;
            };
            scanned = scanned.saturating_add(1);
            last = Some(ScanPosition { rank, key });
            if ok {
                hits.push((key, version));
            }
            let (Some(head), Some(rows)) = (heads.get_mut(i), cursors.get_mut(i)) else {
                break;
            };
            *head = next(rows)?;
        }
        Ok(ScanPage {
            hits,
            scanned,
            next: if heads.iter().any(Option::is_some) {
                last
            } else {
                None
            },
        })
    }
}

impl SearchIndex {
    /// A random sample of up to `limit` matching keys, reading at most `max_scan_rows` rows.
    /// The inner `Err(())` means the conditions are `INVALID`.
    ///
    /// # Errors
    ///
    /// Returns an outer error if the reader, SQL preparation, scanning or stored row decoding fails.
    /// Invalid conditions are reported as the inner `Err(())`.
    pub fn query(
        &self,
        conditions: &[Condition],
        limit: u32,
        max_scan_rows: u32,
    ) -> Result<std::result::Result<Found, ()>> {
        self.query_cursor(conditions, limit, max_scan_rows, None)
    }

    /// Scan one bounded page in randomized-rank order from the supplied continuation.
    ///
    /// # Errors
    /// Returns storage errors as in [`Self::query`]. Invalid filters or positions use the inner error.
    pub fn query_cursor(
        &self,
        conditions: &[Condition],
        limit: u32,
        max_scan_rows: u32,
        cursor: Option<&[u8]>,
    ) -> Result<std::result::Result<Found, ()>> {
        let after = match cursor {
            None | Some([]) => None,
            Some(bytes) => {
                let Some(position) = ScanPosition::decode(bytes) else {
                    return Ok(Err(()));
                };
                Some(position)
            }
        };
        let Ok(mut filters) = prepare_filters(conditions) else {
            return Ok(Err(()));
        };
        let applied = filters.iter().map(|f| f.field).collect();
        let limit = match limit {
            0 => 50,
            n => n.min(200),
        } as usize;
        let (scopes, predicate) = query_scopes(&mut filters);
        let db = self.reader()?;
        let scan = Scan {
            db: &db,
            scopes: &scopes,
            predicate: &predicate,
        };
        if cursor.is_some() {
            let lower = after.map_or(i64::MIN, |position| position.rank);
            let page = scan.range(lower, i64::MAX, after, max_scan_rows, limit)?;
            let partial = page.hits.len() < limit && page.next.is_some() || self.refilling();
            return Ok(Ok(Found {
                hits: page.hits,
                applied,
                partial,
                next_cursor: Some(page.next.map_or_else(Vec::new, ScanPosition::encode)),
            }));
        }
        self.sample(&scan, applied, max_scan_rows, limit)
    }

    fn sample(
        &self,
        scan: &Scan<'_>,
        applied: Vec<u32>,
        max_scan_rows: u32,
        limit: usize,
    ) -> Result<std::result::Result<Found, ()>> {
        let start = i64::from_ne_bytes(rand_bytes()?);
        let (mut hits, mut scanned) = (Vec::new(), 0u32);
        // From `start` up, then wrap to below `start`.
        for (lo, hi) in [(start, i64::MAX), (i64::MIN, start.saturating_sub(1))] {
            if hits.len() >= limit || scanned >= max_scan_rows || lo > hi {
                break;
            }
            let page = scan.range(
                lo,
                hi,
                None,
                max_scan_rows.saturating_sub(scanned),
                limit.saturating_sub(hits.len()),
            )?;
            hits.extend(page.hits);
            scanned = scanned.saturating_add(page.scanned);
        }
        // A refilling index misses keys: clients complete the results from other nodes.
        let partial = hits.len() < limit && scanned >= max_scan_rows || self.refilling();
        Ok(Ok(Found {
            hits,
            applied,
            partial,
            next_cursor: None,
        }))
    }
}

/// A scanned row: key, version, `r` and whether the other filters matched.
type Head = ([u8; 32], u64, i64, bool);

fn lowest_head(heads: &[Option<Head>]) -> Option<usize> {
    heads
        .iter()
        .enumerate()
        .filter_map(|(i, head)| head.as_ref().map(|head| (i, (head.2, head.0))))
        .min_by_key(|(_, position)| *position)
        .map(|(i, _)| i)
}

fn next(rows: &mut rusqlite::Rows<'_>) -> Result<Option<Head>> {
    let Some(row) = rows.next().map_err(storage_error)? else {
        return Ok(None);
    };
    let key: Vec<u8> = row.get(0).map_err(storage_error)?;
    Ok(Some((
        key.try_into().map_err(|_| storage_error("bad key"))?,
        row.get::<_, i64>(1).map_err(storage_error)?.unsigned_abs(),
        row.get(2).map_err(storage_error)?,
        row.get(3).map_err(storage_error)?,
    )))
}
