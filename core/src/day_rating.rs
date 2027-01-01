//! One rating from 1 to 10 for a journal day (SPEC.md §8), separate from the
//! 0–5 stars on entries. No entry is needed to rate a day.
//!
//! A rating is kept in `synced_settings` under
//! `day_rating:<journal_id>:<YYYY-MM-DD>` rather than in a column of its own.
//! App versions from before ratings existed store, forward and snapshot any
//! setting key they're given, but drop columns they don't know, so this way a
//! rating survives passing through an old device and is there once it updates.

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use crate::error::{CoreError, Result};
use crate::store::{DEFAULT_JOURNAL, Store, parse_date};

const PREFIX: &str = "day_rating:";

pub(crate) fn key(journal: &str, date: &str) -> String {
    format!("{PREFIX}{journal}:{date}")
}

/// A stored value as a rating; anything else (cleared, or not 1–10) is none.
fn parse(value: Option<String>) -> Option<i32> {
    value.and_then(|v| v.parse().ok()).filter(|r| (1..=10).contains(r))
}

pub(crate) fn get(conn: &Connection, journal: &str, date: &str) -> Result<Option<i32>> {
    let value: Option<String> = conn
        .query_row(
            "select value from synced_settings where id = ?1 and deleted_at is null",
            [key(journal, date)],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    Ok(parse(value))
}

/// The rated days of a journal from `first` to `last`, both included.
pub(crate) fn between(conn: &Connection, journal: &str, first: &str, last: &str) -> Result<BTreeMap<String, i32>> {
    let mut stmt = conn.prepare_cached(
        "select id, value from synced_settings where id between ?1 and ?2 and deleted_at is null",
    )?;
    let start = key(journal, "").len();
    let rows = stmt.query_map(params![key(journal, first), key(journal, last)], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
    })?;
    let mut out = BTreeMap::new();
    for row in rows {
        let (id, value) = row?;
        if let Some(rating) = parse(value) {
            out.insert(id[start..].to_string(), rating);
        }
    }
    Ok(out)
}

/// Every rating as (journal, date, rating), for export.
pub(crate) fn all(conn: &Connection) -> Result<Vec<(String, String, i32)>> {
    let mut stmt = conn.prepare(
        "select id, value from synced_settings
         where substr(id, 1, length(?1)) = ?1 and deleted_at is null order by id",
    )?;
    let rows = stmt.query_map([PREFIX], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)))?;
    let mut out = Vec::new();
    for row in rows {
        let (id, value) = row?;
        // The date is after the last colon; a journal id may hold colons.
        if let (Some((journal, date)), Some(rating)) = (id[PREFIX.len()..].rsplit_once(':'), parse(value)) {
            out.push((journal.to_string(), date.to_string(), rating));
        }
    }
    Ok(out)
}

#[uniffi::export]
impl Store {
    /// Rates a day from 1 to 10, or clears its rating with none. Without a
    /// journal, the default one.
    pub fn set_day_rating(&self, journal_id: Option<String>, date: String, rating: Option<i32>) -> Result<()> {
        parse_date(&date)?;
        if let Some(r) = rating
            && !(1..=10).contains(&r)
        {
            return Err(CoreError::Invalid(format!("day rating {r}: want 1 to 10")));
        }
        let journal = journal_id.unwrap_or_else(|| DEFAULT_JOURNAL.to_string());
        self.write(
            "synced_settings",
            &key(&journal, &date),
            json!({ "value": rating.map(|r| r.to_string()), "deleted_at": null }),
        )
    }

    /// A day's rating from 1 to 10, if it has one.
    pub fn day_rating(&self, journal_id: Option<String>, date: String) -> Result<Option<i32>> {
        let journal = journal_id.unwrap_or_else(|| DEFAULT_JOURNAL.to_string());
        get(&self.lock().conn, &journal, &date)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::IncomingOps;
    use crate::transfer::ExportFormat;
    use std::sync::Arc;

    fn store() -> Arc<Store> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("j.sqlite").to_str().unwrap().to_string();
        std::mem::forget(dir);
        Store::open(path).unwrap()
    }

    fn pair() -> (Arc<Store>, Arc<Store>) {
        let (a, b) = (store(), store());
        let key = a.generate_journal_key().unwrap();
        a.set_journal_key(key.clone()).unwrap();
        b.set_journal_key(key).unwrap();
        (a, b)
    }

    fn tmp(name: &str) -> String {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(name).to_str().unwrap().to_string();
        std::mem::forget(dir);
        p
    }

    /// Pushes what `from` has queued and has `to` pull it.
    fn send(from: &Store, to: &Store, seq: &mut i64) {
        let Some(batch) = from.outgoing_batch(1000).unwrap() else { return };
        assert!(!batch.payload.contains("day_rating"), "payload must be ciphertext");
        *seq += 1;
        to.apply_incoming(vec![IncomingOps { seq: *seq, device_id: from.device_id(), payload: batch.payload }])
            .unwrap();
        from.push_succeeded(batch.batch_id).unwrap();
    }

    const DAY: &str = "2026-10-03";

    fn rating(s: &Store) -> Option<i32> {
        s.day_rating(None, DAY.into()).unwrap()
    }

    #[test]
    fn set_change_and_clear_a_day_rating() {
        let s = store();
        assert_eq!(rating(&s), None);
        s.set_day_rating(None, DAY.into(), Some(1)).unwrap();
        s.set_day_rating(None, DAY.into(), Some(10)).unwrap();
        assert_eq!(rating(&s), Some(10));
        for bad in [0, 11, -3] {
            assert!(s.set_day_rating(None, DAY.into(), Some(bad)).is_err());
        }
        assert!(s.set_day_rating(None, "yesterday".into(), Some(5)).is_err());
        assert_eq!(rating(&s), Some(10));
        s.set_day_rating(None, DAY.into(), None).unwrap();
        assert_eq!(rating(&s), None);
        // Nothing was written to get here, and the day has no entry.
        assert!(s.day(DAY.into(), None).unwrap().is_empty());
    }

    #[test]
    fn the_month_marks_rated_days_apart_from_entry_ratings() {
        let s = store();
        s.set_day_rating(None, DAY.into(), Some(8)).unwrap();
        s.set_day_rating(None, "2026-11-01".into(), Some(2)).unwrap();
        let month = s.month("2026-10".into(), None).unwrap();
        assert_eq!(month.len(), 1);
        assert_eq!((month[0].entry_count, month[0].rating, month[0].day_rating), (0, None, Some(8)));

        let e = s.create_entry(None, DAY.into(), None).unwrap();
        s.set_rating(e.id, Some(2.0)).unwrap();
        let month = s.month("2026-10".into(), None).unwrap();
        assert_eq!((month[0].entry_count, month[0].rating, month[0].day_rating), (1, Some(2.0), Some(8)));

        // Cleared, with nothing written: no mark.
        s.set_day_rating(None, "2026-11-01".into(), None).unwrap();
        assert!(s.month("2026-11".into(), None).unwrap().is_empty());
    }

    #[test]
    fn each_journal_has_its_own_rating() {
        let s = store();
        let work = s.create_journal("Work".into(), None).unwrap().id;
        s.set_day_rating(None, DAY.into(), Some(8)).unwrap();
        s.set_day_rating(Some(work.clone()), DAY.into(), Some(3)).unwrap();
        assert_eq!(rating(&s), Some(8));
        assert_eq!(s.day_rating(Some(work.clone()), DAY.into()).unwrap(), Some(3));
        assert_eq!(s.month("2026-10".into(), Some(work)).unwrap()[0].day_rating, Some(3));
    }

    #[test]
    fn ratings_and_clearing_sync_encrypted_and_the_later_one_wins() {
        let (a, b) = pair();
        let mut seq = 0;
        a.set_day_rating(None, DAY.into(), Some(7)).unwrap();
        send(&a, &b, &mut seq);
        assert_eq!(rating(&b), Some(7));

        b.set_day_rating(None, DAY.into(), None).unwrap();
        send(&b, &a, &mut seq);
        assert_eq!(rating(&a), None);

        // Both change it before either syncs: they converge on the later one.
        a.set_day_rating(None, DAY.into(), Some(2)).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        b.set_day_rating(None, DAY.into(), Some(9)).unwrap();
        send(&a, &b, &mut seq);
        send(&b, &a, &mut seq);
        assert_eq!((rating(&a), rating(&b)), (Some(9), Some(9)));
    }

    /// Versions without ratings only have generic settings, which is all a
    /// rating is to them: kept, and passed on in their snapshots.
    #[test]
    fn a_rating_is_an_ordinary_setting_and_is_in_snapshots() {
        let (a, b) = pair();
        a.set_day_rating(None, DAY.into(), Some(6)).unwrap();
        assert_eq!(a.setting(format!("day_rating:{DEFAULT_JOURNAL}:{DAY}")).unwrap().as_deref(), Some("6"));
        let snap = a.snapshot().unwrap();
        b.apply_snapshot(snap.seq, snap.payload).unwrap();
        assert_eq!(rating(&b), Some(6));
    }

    #[test]
    fn json_export_carries_ratings_and_import_never_replaces_one() {
        let (a, b) = (store(), store());
        a.set_day_rating(None, DAY.into(), Some(4)).unwrap();
        a.set_day_rating(None, "2026-10-04".into(), Some(5)).unwrap();
        a.set_day_rating(None, "2026-10-05".into(), Some(5)).unwrap();
        a.set_day_rating(None, "2026-10-05".into(), None).unwrap();
        let path = tmp("journal.json");
        a.export(ExportFormat::Json, path.clone(), None).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(json["day_ratings"].as_array().unwrap().len(), 2);

        b.set_day_rating(None, DAY.into(), Some(9)).unwrap();
        assert_eq!(b.preview_import(path.clone()).unwrap().day_ratings, 1);
        assert_eq!(b.import_file(path.clone(), None).unwrap().day_ratings, 1);
        assert_eq!(b.preview_import(path.clone()).unwrap().day_ratings, 0);
        assert_eq!(b.import_file(path, None).unwrap().day_ratings, 0);
        assert_eq!(rating(&b), Some(9));
        assert_eq!(b.day_rating(None, "2026-10-04".into()).unwrap(), Some(5));
        assert_eq!(b.day_rating(None, "2026-10-05".into()).unwrap(), None);
    }

    #[test]
    fn an_export_from_before_ratings_still_imports() {
        let s = store();
        let path = tmp("old.json");
        std::fs::write(&path, r#"{"format":"librelog","version":1,"journals":[],"entries":[]}"#).unwrap();
        assert_eq!(s.import_file(path, None).unwrap().imported, 0);
    }
}
