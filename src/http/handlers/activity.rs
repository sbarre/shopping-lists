use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Item, ItemEvent, List, Person, User};

const PAGE_SIZE: u64 = 100;

#[laravel::query]
pub struct ActivityPage {
    pub before: Option<i64>,
}

#[derive(Serialize)]
pub struct Named {
    pub id: i64,
    pub name: String,
}

/// An audit event with what the feed shows around it: who, which item, which list.
#[derive(Serialize)]
pub struct ActivityEntry {
    #[serde(flatten)]
    pub event: ItemEvent,
    pub actor: Option<Person>,
    pub item: Named,
    pub list: Named,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(page): Query<ActivityPage>,
) -> laravel::Result<Json<Vec<ActivityEntry>>> {
    Ok(Json(feed(&user, page.before).await?))
}

pub async fn page(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let events = feed(&user, None).await?;

    Ok(inertia::render("Activity", props! { events }))
}

/// The newest events (older than `before`, if given) from lists the user can see.
async fn feed(user: &User, before: Option<i64>) -> laravel::Result<Vec<ActivityEntry>> {
    let mut list_names = HashMap::new();

    for list in List::query().get().await? {
        if list.is_visible_to(user).await? {
            list_names.insert(list.id, list.name);
        }
    }

    let list_ids: Vec<i64> = list_names.keys().copied().collect();
    let mut query = ItemEvent::query()
        .filter(ItemEvent::list_id.is_in(&list_ids))
        .order_by(ItemEvent::id.desc())
        .limit(PAGE_SIZE);

    if let Some(before) = before {
        query = query.filter(ItemEvent::id.lt(before));
    }

    let events = query.get().await?;
    let actors = ItemEvent::actors(&events).await?;
    let item_names = item_names(&events).await?;

    Ok(events
        .into_iter()
        .filter_map(|event| {
            let list_id = event.list_id?;

            Some(ActivityEntry {
                actor: actors.get(&event.actor_id).cloned(),
                item: Named {
                    id: event.item_id,
                    name: item_names.get(&event.item_id).cloned().unwrap_or_default(),
                },
                list: Named {
                    id: list_id,
                    name: list_names.get(&list_id)?.clone(),
                },
                event,
            })
        })
        .collect())
}

/// Current item names, falling back to the name recorded when an item was deleted.
async fn item_names(events: &[ItemEvent]) -> laravel::Result<HashMap<i64, String>> {
    let ids: Vec<i64> = events.iter().map(|event| event.item_id).collect();

    let mut names: HashMap<i64, String> = Item::query()
        .filter(Item::id.is_in(&ids))
        .get()
        .await?
        .into_iter()
        .map(|item| (item.id, item.name))
        .collect();

    let deleted: Vec<i64> = ids.into_iter().filter(|id| !names.contains_key(id)).collect();

    for event in ItemEvent::query()
        .filter(ItemEvent::item_id.is_in(&deleted) & ItemEvent::action.eq("deleted"))
        .get()
        .await?
    {
        if let Some(name) = event.changes["name"].as_str() {
            names.insert(event.item_id, name.to_string());
        }
    }

    Ok(names)
}
