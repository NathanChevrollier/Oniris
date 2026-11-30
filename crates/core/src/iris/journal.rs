//! Journal d'IRIS (lecture seule) : messages et actions entrelacés par date.
//! Aucun lien fiable message ↔ action en base : on les présente donc chronologiquement.
use crate::CoreError;
use rusqlite::Connection;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JournalRow {
    /// `message` ou `action`.
    pub kind: String,
    pub ts_ms: i64,
    /// Rôle (`user`/`iris`) ou nom de l'outil.
    pub label: String,
    /// Texte du message ou arguments JSON de l'action.
    pub detail: String,
    /// Statut de l'action (`None` pour un message).
    pub status: Option<String>,
    pub result: Option<String>,
}

/// Les `limit` entrées les plus récentes. `only_failed` : actions non abouties seulement (échec, refus, expirée, interrompue).
pub fn recent(c: &Connection, limit: usize, only_failed: bool) -> Result<Vec<JournalRow>, CoreError> {
    let mut st = c.prepare(
        "SELECT * FROM (
           SELECT 'message', ts_ms, role, shown_text, NULL, NULL FROM (SELECT * FROM messages WHERE ?2 = 0 ORDER BY ts_ms DESC LIMIT ?1)
           UNION ALL
           SELECT 'action', ts_ms, tool, args, status, result FROM (
             SELECT * FROM actions WHERE ?2 = 0 OR status IN ('failed','rejected','expired','interrupted') ORDER BY ts_ms DESC LIMIT ?1)
         ) ORDER BY ts_ms DESC LIMIT ?1",
    )?;
    let rows = st.query_map(rusqlite::params![limit as i64, only_failed], |r| {
        Ok(JournalRow { kind: r.get(0)?, ts_ms: r.get(1)?, label: r.get(2)?, detail: r.get(3)?, status: r.get(4)?, result: r.get(5)? })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entrelace_et_filtre_les_echecs() {
        let c = crate::test_util::db();
        c.execute("INSERT INTO conversations(started_ms, last_ms) VALUES (0, 0)", []).unwrap();
        c.execute("INSERT INTO messages(conversation_id, ts_ms, role, planner_text, shown_text) VALUES (1, 10, 'user', 'p', 'ouvre discord')", []).unwrap();
        for (ts, st, res) in [(20, "failed", Some("introuvable")), (30, "done", None)] {
            c.execute("INSERT INTO actions(ts_ms, tool, args, origin, provenance, status, result) VALUES (?1,'apps.open','{}','u','u',?2,?3)", rusqlite::params![ts, st, res]).unwrap();
        }
        let all = recent(&c, 50, false).unwrap();
        assert_eq!(all.iter().map(|r| r.ts_ms).collect::<Vec<_>>(), [30, 20, 10]);
        assert_eq!((all[2].kind.as_str(), all[2].detail.as_str()), ("message", "ouvre discord"));
        let bad = recent(&c, 50, true).unwrap();
        assert_eq!(bad.len(), 1);
        assert_eq!(bad[0].result.as_deref(), Some("introuvable"));
        assert_eq!(recent(&c, 2, false).unwrap().len(), 2);
    }
}
