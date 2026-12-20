use super::{Connection, MAX_RECEIVED};
use rusqlite::params;

const DAY: i64 = 86_400;
const RETENTION: i64 = 30 * DAY;
// Allow small clock differences without retaining far-future version markers.
const FUTURE_SKEW: i64 = 300;

pub(super) const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS `received_markers` (
    `peer` TEXT PRIMARY KEY, `time` INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS `received_clock` (
    `id` INTEGER PRIMARY KEY CHECK (`id` = 1), `time` INTEGER NOT NULL
);";

pub(super) fn prune(db: &Connection, now: i64) -> rusqlite::Result<i64> {
    let effective = db.query_row(
        "SELECT max(?, coalesce((SELECT `time` FROM `received_clock` WHERE `id` = 1), 0))",
        [now],
        |row| row.get::<_, i64>(0),
    )?;
    db.execute(
        "INSERT INTO `received_clock` VALUES (1, ?)
         ON CONFLICT (`id`) DO UPDATE SET `time` = `excluded`.`time`
         WHERE `excluded`.`time` > `received_clock`.`time`",
        [effective],
    )?;
    let cutoff = effective.saturating_sub(RETENTION);
    db.execute("DELETE FROM `received_markers` WHERE `time` <= ?", [cutoff])?;
    db.execute(
        "INSERT INTO `received_markers` (`peer`, `time`)
         SELECT `peer`, `time` FROM `received` WHERE `received` <= ? AND `time` > ?
         ON CONFLICT (`peer`) DO UPDATE SET `time` = max(`time`, `excluded`.`time`)",
        params![cutoff, cutoff],
    )?;
    db.execute("DELETE FROM `received` WHERE `received` <= ?", [cutoff])?;
    Ok(effective)
}

pub(super) fn admits(db: &Connection, peer: &str, time: i64, now: i64) -> rusqlite::Result<bool> {
    if time <= now.saturating_sub(RETENTION) || time > now.saturating_add(FUTURE_SKEW) {
        return Ok(false);
    }
    let previous = db.query_row(
        "SELECT max(`time`) FROM (
             SELECT `time` FROM `received` WHERE `peer` = ?
             UNION ALL
             SELECT `time` FROM `received_markers` WHERE `peer` = ?
         )",
        [peer, peer],
        |row| row.get::<_, Option<i64>>(0),
    )?;
    if let Some(previous) = previous {
        return Ok(time > previous);
    }
    db.query_row(
        "SELECT (SELECT count(*) FROM `received`) + (SELECT count(*) FROM `received_markers`) < ?",
        [MAX_RECEIVED],
        |row| row.get(0),
    )
}
