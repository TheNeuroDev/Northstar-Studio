//! Chat answers as the model wrote them, line by line, so that one goes on when the page is closed and can still be read after a
//! restart. The page puts the finished text into the chat itself; what is kept here is only for picking it up, for a week.
use super::{Data, ME, Res, now};
use rusqlite::OptionalExtension;

impl Data {
    pub fn answer_begins(&self, id: &str, chat: &str) -> Res<bool> { Ok(self.db()?.execute("INSERT OR IGNORE INTO answers(owner, id, chat, asked) VALUES(?1, ?2, ?3, ?4)", (ME, id, chat, now()))? == 1) }
    /// `more`: whole lines, each with its end.
    pub fn answer_goes_on(&self, id: &str, more: &str, over: bool) -> Res<()> {
        self.db()?.execute("UPDATE answers SET body = body || ?3, ended = CASE WHEN ?4 THEN ?5 END WHERE owner = ?1 AND id = ?2 AND ended IS NULL", (ME, id, more, over, now()))?;
        Ok(())
    }
    /// Its lines, and whether it has ended.
    pub fn answer(&self, id: &str) -> Res<Option<(Vec<String>, bool)>> {
        let r: Option<(String, bool)> = self.db()?.query_row("SELECT body, ended IS NOT NULL FROM answers WHERE owner = ?1 AND id = ?2", (ME, id), |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        Ok(r.map(|(b, e)| (b.lines().map(str::to_string).collect(), e)))
    }
    /// At a start: what was being written when the program ended keeps its text and says so.
    pub fn end_answers(&self, last: &str) -> Res<usize> { Ok(self.db()?.execute("UPDATE answers SET body = body || ?1, ended = ?2 WHERE ended IS NULL", (format!("{last}\n"), now()))?) }
    pub fn prune_answers(&self) -> Res<()> { self.db()?.execute("DELETE FROM answers WHERE asked < ?1", [now() - 7 * 86_400_000])?; Ok(()) }
}
