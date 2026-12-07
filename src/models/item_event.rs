use std::collections::HashMap;

use laravel::model::{create, model};
use laravel::time::Timestamp;

use crate::models::Person;

#[model]
pub struct ItemEvent {
    pub id: i64,
    pub item_id: i64,
    pub list_id: Option<i64>,
    pub actor_id: i64,
    pub action: String,
    pub changes: serde_json::Value,
    pub at: Timestamp,
}

impl ItemEvent {
    /// Appends one immutable audit event. `changes` holds the field-by-field
    /// before → after state for updates, or the item's values when it was
    /// created or deleted.
    pub async fn record(
        item_id: i64,
        list_id: i64,
        actor_id: i64,
        action: &str,
        changes: serde_json::Value,
    ) -> laravel::Result<()> {
        create!(ItemEvent {
            item_id,
            list_id: Some(list_id),
            actor_id,
            action: action.to_string(),
            changes,
            at: Timestamp::now(),
        })
        .await?;

        Ok(())
    }

    /// The events' actors who still have accounts: events deliberately outlive them.
    pub async fn actors(events: &[ItemEvent]) -> laravel::Result<HashMap<i64, Person>> {
        let ids: Vec<i64> = events.iter().map(|event| event.actor_id).collect();

        Ok(Person::query()
            .filter(Person::id.is_in(&ids) & Person::active())
            .get()
            .await?
            .into_iter()
            .map(|person| (person.id, person))
            .collect())
    }
}
