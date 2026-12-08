use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::{Created, NoContent};
use laravel::model::{Joined, create, joined, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::{Field, RuleError, Sometimes, ValidationRule, invalid};
use serde_json::json;

use crate::http::handlers::activity::Named;
use crate::models::{Entry, Group, Item, ItemEvent, List, ListEntry, Person, Recipe, Store, User};

/// Quantity must be strictly greater than zero.
pub struct PositiveQuantity;

impl ValidationRule for PositiveQuantity {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let positive = field.value.as_ref().is_some_and(|value| {
            value
                .as_number()
                .and_then(serde_json::Number::as_f64)
                .or_else(|| value.as_str().and_then(|text| text.parse::<f64>().ok()))
                .is_some_and(|quantity| quantity > 0.0)
        });

        if positive {
            Ok(())
        } else {
            Err(field.reject("The :attribute field must be greater than zero."))
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct NewItem {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(PositiveQuantity)]
    #[schemars(with = "Option<f64>")]
    pub quantity: Option<Decimal>,
    #[serde(default)]
    #[validate(each(exists(Group::id)))]
    pub groups: Vec<i64>,
    #[serde(default)]
    #[validate(each(exists(Store::id)))]
    pub stores: Vec<i64>,
}

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateItem {
    #[validate(required, max_length(255))]
    #[schemars(with = "Option<String>")]
    pub name: Sometimes<String>,
    #[validate(PositiveQuantity)]
    #[schemars(with = "Option<f64>")]
    pub quantity: Sometimes<Decimal>,
    #[schemars(with = "Option<bool>")]
    pub purchased: Sometimes<bool>,
    #[validate(max_length(1000))]
    #[schemars(with = "Option<String>")]
    pub notes: Sometimes<Option<String>>,
    #[validate(each(exists(Group::id)))]
    #[schemars(with = "Option<Vec<i64>>")]
    pub groups: Sometimes<Vec<i64>>,
    #[validate(each(exists(Store::id)))]
    #[schemars(with = "Option<Vec<i64>>")]
    pub stores: Sometimes<Vec<i64>>,
}

#[laravel::query]
#[derive(schemars::JsonSchema)]
pub struct ItemFilters {
    #[validate(exists(Store::id))]
    pub store: Option<i64>,
    #[validate(exists(Group::id))]
    pub group: Option<i64>,
    pub purchased: Option<bool>,
    /// Only the items in this recipe.
    #[validate(exists(Recipe::id))]
    pub recipe: Option<i64>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    list: List,
    Query(filters): Query<ItemFilters>,
) -> laravel::Result<Json<Vec<Entry>>> {
    ensure_visible(&list, &user).await?;

    let offered_groups = list.groups().query().pluck(Group::id).await?;
    let offered_stores = list.stores().query().pluck(Store::id).await?;
    let in_recipe = match filters.recipe {
        Some(id) => Some(recipe_items(id, &user).await?),
        None => None,
    };

    let entries = on_list(&list)
        .await?
        .into_iter()
        .filter(|entry| filters.purchased.is_none_or(|purchased| entry.purchased == purchased))
        .filter(|entry| in_recipe.as_ref().is_none_or(|ids| ids.contains(&entry.id)))
        .filter(|entry| {
            passes(
                &entry.stores.iter().map(|store| store.id).collect::<Vec<_>>(),
                &offered_stores,
                filters.store,
            )
        })
        .filter(|entry| {
            passes(
                &entry.groups.iter().map(|group| group.id).collect::<Vec<_>>(),
                &offered_groups,
                filters.group,
            )
        })
        .collect();

    Ok(Json(entries))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    list: List,
    Valid(input): Valid<NewItem>,
) -> laravel::Result<Response> {
    let (entry, added) = put_on_list(&user, &list, &input).await?;

    Ok(if added {
        Created(entry).into_response()
    } else {
        Json(entry).into_response()
    })
}

/// Puts the named item on `list` to buy, creating it in the catalogue when it's new. The flag is
/// whether the item wasn't on the list before.
pub async fn put_on_list(user: &User, list: &List, input: &NewItem) -> laravel::Result<(Entry, bool)> {
    ensure_visible(list, user).await?;

    let name = input.name.trim();

    if name.is_empty() {
        invalid!(name => "The name field is required.");
    }

    let item = match named(name).await? {
        Some(item) => item,
        None => {
            let item = create!(Item { name }).await?;

            item.groups().sync(&input.groups).await?;
            item.stores().sync(&input.stores).await?;

            item
        }
    };

    if list.items().joined().find(item.id).await?.is_some() {
        let before = entry(list, item.id).await?;
        let mut values = ListEntry::values().purchased(false);

        if let Some(quantity) = input.quantity.clone() {
            values = values.quantity(quantity);
        }

        list.items().update_join_row(&item, values).await?;

        let after = entry(list, item.id).await?;
        record_changes(list, user, &before, &after).await?;

        return Ok((Entry::new(list.id, &after), false));
    }

    let quantity = input
        .quantity
        .clone()
        .unwrap_or_else(|| "1".parse().expect("valid default quantity"));
    list.items().attach((&item, joined!(ListEntry { quantity }))).await?;

    let added = entry(list, item.id).await?;
    ItemEvent::record(item.id, list.id, user.id, "created", audited(&added)).await?;

    Ok((Entry::new(list.id, &added), true))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    list: List,
    mut item: Item,
    Valid(input): Valid<UpdateItem>,
) -> laravel::Result<Json<Entry>> {
    ensure_visible(&list, &user).await?;

    let before = entry(&list, item.id).await?;

    if let Some(name) = input.name.present() {
        let name = name.trim();

        if name.is_empty() {
            invalid!(name => "The name field is required.");
        }

        if named(name).await?.is_some_and(|other| other.id != item.id) {
            invalid!(name => "Another item already has this name.");
        }

        update!(item { name }).await?;
    }

    if let Some(groups) = input.groups.present() {
        item.groups().sync(groups).await?;
    }

    if let Some(stores) = input.stores.present() {
        item.stores().sync(stores).await?;
    }

    if input.quantity.present().is_some() || input.purchased.present().is_some() || !input.notes.is_missing() {
        let mut values = ListEntry::values();

        if let Some(quantity) = input.quantity.present() {
            values = values.quantity(quantity.clone());
        }

        if let Some(purchased) = input.purchased.present() {
            values = values.purchased(*purchased);
        }

        if !input.notes.is_missing() {
            values = values.notes(input.notes.present().cloned().flatten());
        }

        list.items().update_join_row(&item, values).await?;
    }

    let after = entry(&list, item.id).await?;
    record_changes(&list, &user, &before, &after).await?;

    Ok(Json(Entry::new(list.id, &after)))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, list: List, item: Item) -> laravel::Result<NoContent> {
    ensure_visible(&list, &user).await?;

    let removed = entry(&list, item.id).await?;

    list.items().detach(&item).await?;

    ItemEvent::record(item.id, list.id, user.id, "deleted", audited(&removed)).await?;

    Ok(NoContent)
}

#[laravel::query]
#[derive(schemars::JsonSchema)]
pub struct SearchItems {
    pub q: Option<String>,
    #[validate(exists(Store::id))]
    pub store: Option<i64>,
    #[validate(exists(Group::id))]
    pub group: Option<i64>,
}

pub async fn search(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<SearchItems>,
) -> laravel::Result<Json<Vec<Item>>> {
    let visible_lists: Vec<i64> = List::visible(&user).await?.iter().map(|list| list.id).collect();

    let mut query = Item::query().with((
        Item::groups,
        Item::stores,
        Item::lists.query(|lists| lists.filter(List::active())),
    ));

    if let Some(text) = filters.q.as_deref().map(str::trim).filter(|text| !text.is_empty()) {
        query = query.filter(Item::name.contains(text));
    }

    let mut items: Vec<Item> = query
        .get()
        .await?
        .into_iter()
        .filter(|item| item.lists.is_empty() || item.lists.iter().any(|list| visible_lists.contains(&list.id)))
        .filter(|item| {
            passes(
                &item.stores.iter().map(|store| store.id).collect::<Vec<_>>(),
                &[],
                filters.store,
            )
        })
        .filter(|item| {
            passes(
                &item.groups.iter().map(|group| group.id).collect::<Vec<_>>(),
                &[],
                filters.group,
            )
        })
        .collect();

    items.sort_by_key(|item| item.name.to_lowercase());

    Ok(Json(items))
}

/// An audit event with its actor (`None` once their account is deleted) and list.
#[derive(serde::Serialize)]
pub struct EventWithActor {
    #[serde(flatten)]
    pub event: ItemEvent,
    pub actor: Option<Person>,
    pub list: Named,
}

pub async fn events(
    Authenticated(user): Authenticated<User>,
    item: Item,
) -> laravel::Result<Json<Vec<EventWithActor>>> {
    if !item.is_visible_to(&user).await? {
        laravel::abort!(404);
    }

    let list_names: HashMap<i64, String> = List::visible(&user)
        .await?
        .into_iter()
        .map(|list| (list.id, list.name))
        .collect();
    let list_ids: Vec<i64> = list_names.keys().copied().collect();

    let events = ItemEvent::query()
        .filter(ItemEvent::item_id.eq(item.id) & ItemEvent::list_id.is_in(&list_ids))
        .order_by(ItemEvent::id.desc())
        .get()
        .await?;

    let actors = ItemEvent::actors(&events).await?;

    Ok(Json(
        events
            .into_iter()
            .filter_map(|event| {
                let list_id = event.list_id?;

                Some(EventWithActor {
                    actor: actors.get(&event.actor_id).cloned(),
                    list: Named {
                        id: list_id,
                        name: list_names.get(&list_id)?.clone(),
                    },
                    event,
                })
            })
            .collect(),
    ))
}

/// The list's entries, alphabetically ignoring case.
pub async fn on_list(list: &List) -> laravel::Result<Vec<Entry>> {
    let mut entries: Vec<Entry> = list
        .items()
        .joined()
        .query(|items| items.with((Item::groups, Item::stores)))
        .get()
        .await?
        .iter()
        .map(|item| Entry::new(list.id, item))
        .collect();

    entries.sort_by_key(|entry| entry.name.to_lowercase());

    Ok(entries)
}

/// Puts the item on the list, quantity 1, bought or to buy, and records it.
pub(crate) async fn put_on(list: &List, user: &User, item: &Item, purchased: bool) -> laravel::Result<()> {
    let quantity: Decimal = "1".parse().expect("valid default quantity");
    list.items()
        .attach((item, joined!(ListEntry { quantity, purchased })))
        .await?;

    let added = entry(list, item.id).await?;

    ItemEvent::record(item.id, list.id, user.id, "created", audited(&added)).await
}

/// Marks the item on the list bought or to buy, recording any change.
pub(crate) async fn set_purchased(list: &List, user: &User, item: &Item, purchased: bool) -> laravel::Result<()> {
    let before = entry(list, item.id).await?;
    list.items()
        .update_join_row(item, ListEntry::values().purchased(purchased))
        .await?;
    let after = entry(list, item.id).await?;

    record_changes(list, user, &before, &after).await
}

async fn ensure_visible(list: &List, user: &User) -> laravel::Result<()> {
    if !list.is_visible_to(user).await? {
        laravel::abort!(404);
    }

    Ok(())
}

/// The catalogue item with this name, ignoring case.
pub(crate) async fn named(name: &str) -> laravel::Result<Option<Item>> {
    Item::query()
        .filter(db::raw!("lower(name) = lower({name})"))
        .first()
        .await
}

async fn entry(list: &List, item_id: i64) -> laravel::Result<Joined<Item, ListEntry>> {
    let found = list
        .items()
        .joined()
        .query(|items| items.with((Item::groups, Item::stores)))
        .find(item_id)
        .await?;

    match found {
        Some(entry) => Ok(entry),
        None => laravel::abort!(404),
    }
}

/// The ids of a recipe's items; one the user can't see is as good as missing.
async fn recipe_items(id: i64, user: &User) -> laravel::Result<Vec<i64>> {
    let recipe = Recipe::find_or_fail(id).await?;

    if !recipe.is_visible_to(user).await? {
        invalid!(recipe => "The selected recipe is invalid.");
    }

    recipe.items().query().pluck(Item::id).await
}

/// Whether tags pass a group or store filter: `wanted` is among them, or none
/// of them count. With `offered`, only those tags count, as on a list.
fn passes(tags: &[i64], offered: &[i64], wanted: Option<i64>) -> bool {
    let Some(wanted) = wanted else {
        return true;
    };

    let counted: Vec<i64> = tags
        .iter()
        .copied()
        .filter(|tag| offered.is_empty() || offered.contains(tag))
        .collect();

    counted.is_empty() || counted.contains(&wanted)
}

/// The entry's audited values. Group and store names are sorted so the audit
/// compares sets, not pivot join order.
fn audited(entry: &Joined<Item, ListEntry>) -> serde_json::Value {
    let mut groups: Vec<&str> = entry.groups.iter().map(|group| group.name.as_str()).collect();
    let mut stores: Vec<&str> = entry.stores.iter().map(|store| store.name.as_str()).collect();
    groups.sort_unstable();
    stores.sort_unstable();

    json!({
        "name": entry.name,
        "quantity": entry.join.quantity.normalized().to_string(),
        "purchased": entry.join.purchased,
        "notes": entry.join.notes,
        "groups": groups,
        "stores": stores,
    })
}

/// Records what changed between two states of an entry; a no-op records nothing.
async fn record_changes(
    list: &List,
    user: &User,
    before: &Joined<Item, ListEntry>,
    after: &Joined<Item, ListEntry>,
) -> laravel::Result<()> {
    let (from, to) = (audited(before), audited(after));
    let mut changes = serde_json::Map::new();

    for (field, was) in from.as_object().expect("audited values are an object") {
        if &to[field] != was {
            changes.insert(field.clone(), json!({ "from": was, "to": to[field] }));
        }
    }

    if !changes.is_empty() {
        ItemEvent::record(
            after.id,
            list.id,
            user.id,
            "updated",
            serde_json::Value::Object(changes),
        )
        .await?;
    }

    Ok(())
}
