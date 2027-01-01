//! Power and cost: what the graphics card itself says it used, and what that costs at your price. Measured in engines\power.rs; nothing here
//! is estimated. The price, the currency and the two switches are in config\electricity.json, where today's page has them too.
use super::{Ask, Said, no};
use crate::{Door, log};
use std::sync::{Arc, atomic::Ordering::SeqCst};

pub async fn answer(door: &Arc<Door>, a: &Ask<'_>) -> Said {
    let Some(e) = door.engines.clone().filter(|_| a.path == "power") else { return Err(no(404, "not found")) };
    let set = a.post.then(|| a.body.clone());
    let e2 = e.clone();
    let r = tokio::task::spawn_blocking(move || { if let Some(Err(t)) = set.map(|s| e2.set_rate(&s)).transpose()? { return Ok(Err(no(400, t))); } e2.measured().map(Ok) }).await;
    if a.post { e.meter.wake.notify_one(); door.page.changes.fetch_add(1, SeqCst); } // the cost in the Status window follows at once
    match r {
        Ok(Ok(r)) => r,
        Ok(Err(f)) => { log::line(&format!("the cost history: {f}")); Err(no(500, "Northstar can't read or save this right now.")) }
        Err(_) => Err(no(500, "Northstar can't read this right now.")),
    }
}
