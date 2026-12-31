use super::{Ask, Said, no}; use crate::Door; use std::sync::Arc;
pub async fn answer(_: &Arc<Door>, _: &Ask<'_>) -> Said { Err(no(404, "not found")) }
#[derive(Default)] pub struct Sizes;
