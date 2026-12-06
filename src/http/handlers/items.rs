use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::{Created, NoContent};
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::{Field, RuleError, Sometimes, ValidationRule};
use serde_json::json;

use crate::models::{Group, Item, ItemEvent, List, Person, Store, User};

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

fn default_quantity() -> Decimal {
    "1".parse().expect("valid default quantity")
}

#[laravel::input(fills = Item)]
#[validate(authenticated)]
pub struct NewItem {
    #[validate(required, max_length(255))]
    pub name: String,
    #[serde(default = "default_quantity")]
    #[validate(PositiveQuantity)]
    pub quantity: Decimal,
    #[fill(skip)]
    #[serde(default)]
    #[validate(each(exists(Group::id)))]
    pub groups: Vec<i64>,
    #[fill(skip)]
    #[serde(default)]
    #[validate(each(exists(Store::id)))]
    pub stores: Vec<i64>,
}

#[laravel::input(fills = Item)]
#[validate(authenticated)]
pub struct UpdateItem {
    #[validate(required, max_length(255))]
    pub name: Sometimes<String>,
    #[validate(PositiveQuantity)]
    pub quantity: Sometimes<Decimal>,
    pub purchased: Sometimes<bool>,
    #[fill(skip)]
    #[validate(each(exists(Group::id)))]
    pub groups: Sometimes<Vec<i64>>,
    #[fill(skip)]
    #[validate(each(exists(Store::id)))]
    pub stores: Sometimes<Vec<i64>>,
}

#[laravel::query]
pub struct ItemFilters {
    #[validate(exists(Store::id))]
    pub store: Option<i64>,
    #[validate(exists(Group::id))]
    pub group: Option<i64>,
    pub purchased: Option<bool>,
}

/// The item's audited field values. Group and store names are sorted so the
/// audit compares sets, not pivot join order.
async fn field_values(item: &Item) -> laravel::Result<serde_json::Value> {
    let groups = item.groups().query().order_by(Group::name).pluck(Group::name).await?;
    let stores = item.stores().query().order_by(Store::name).pluck(Store::name).await?;

    Ok(json!({
        "name": item.name,
        "quantity": item.quantity.to_string(),
        "purchased": item.purchased,
        "groups": groups,
        "stores": stores,
    }))
}

async fn visible_item(item: &Item, user: &User) -> laravel::Result<()> {
    let list = List::find_or_fail(item.list_id).await?;

    if !list.is_visible_to(user).await? {
        laravel::abort!(404);
    }

    Ok(())
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    list: List,
    Query(filters): Query<ItemFilters>,
) -> laravel::Result<Json<Vec<Item>>> {
    if !list.is_visible_to(&user).await? {
        laravel::abort!(404);
    }

    let mut query = Item::query()
        .filter(Item::list_id.eq(list.id))
        .order_by(db::raw!("lower(name)"))
        .with((Item::groups, Item::stores));

    if let Some(purchased) = filters.purchased {
        query = query.filter(Item::purchased.eq(purchased));
    }

    if let Some(store) = filters.store {
        let matching = Item::query()
            .has_where(Item::stores, Store::id.eq(store))
            .pluck(Item::id)
            .await?;
        let unassociated = Item::query().doesnt_have(Item::stores).pluck(Item::id).await?;

        query = query.filter(Item::id.is_in(matching.into_iter().chain(unassociated)));
    }

    if let Some(group) = filters.group {
        let matching = Item::query()
            .has_where(Item::groups, Group::id.eq(group))
            .pluck(Item::id)
            .await?;
        let unassociated = Item::query().doesnt_have(Item::groups).pluck(Item::id).await?;

        query = query.filter(Item::id.is_in(matching.into_iter().chain(unassociated)));
    }

    Ok(Json(query.get().await?))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    list: List,
    Valid(input): Valid<NewItem>,
) -> laravel::Result<Created<Item>> {
    if !list.is_visible_to(&user).await? {
        laravel::abort!(404);
    }

    let mut item = create!(Item {
        list_id: list.id,
        ..&input
    })
    .await?;

    item.groups().sync(&input.groups).await?;
    item.stores().sync(&input.stores).await?;

    item.load((Item::groups, Item::stores)).await?;

    ItemEvent::record(item.id, item.list_id, user.id, "created", field_values(&item).await?).await?;

    Ok(Created(item))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut item: Item,
    Valid(input): Valid<UpdateItem>,
) -> laravel::Result<Json<Item>> {
    visible_item(&item, &user).await?;

    let before = field_values(&item).await?;

    update!(item { ..&input }).await?;

    if let Some(groups) = input.groups.present() {
        item.groups().sync(groups).await?;
    }

    if let Some(stores) = input.stores.present() {
        item.stores().sync(stores).await?;
    }

    item.load((Item::groups, Item::stores)).await?;

    let after = field_values(&item).await?;

    let mut changes = serde_json::Map::new();

    for (field, from) in before.as_object().expect("audited values are an object") {
        let to = &after[field];

        if to != from {
            changes.insert(field.clone(), json!({ "from": from, "to": to }));
        }
    }

    // A no-op update records nothing.
    if !changes.is_empty() {
        ItemEvent::record(
            item.id,
            item.list_id,
            user.id,
            "updated",
            serde_json::Value::Object(changes),
        )
        .await?;
    }

    Ok(Json(item))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, item: Item) -> laravel::Result<NoContent> {
    visible_item(&item, &user).await?;

    let values = field_values(&item).await?;
    let (item_id, list_id) = (item.id, item.list_id);

    item.delete().await?;

    ItemEvent::record(item_id, list_id, user.id, "deleted", values).await?;

    Ok(NoContent)
}

#[laravel::query]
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
) -> laravel::Result<Json<Vec<serde_json::Value>>> {
    let mut visible_lists = Vec::new();
    let mut list_names = std::collections::HashMap::new();

    for list in List::query().get().await? {
        if list.is_visible_to(&user).await? {
            list_names.insert(list.id, list.name.clone());
            visible_lists.push(list.id);
        }
    }

    if visible_lists.is_empty() {
        return Ok(Json(Vec::new()));
    }

    let mut query = Item::query()
        .filter(Item::list_id.is_in(&visible_lists))
        .with((Item::groups, Item::stores));

    if let Some(text) = filters.q.as_deref().map(str::trim).filter(|text| !text.is_empty()) {
        query = query.filter(Item::name.contains(text));
    }

    if let Some(store) = filters.store {
        let matching = Item::query()
            .has_where(Item::stores, Store::id.eq(store))
            .pluck(Item::id)
            .await?;
        let unassociated = Item::query().doesnt_have(Item::stores).pluck(Item::id).await?;

        query = query.filter(Item::id.is_in(matching.into_iter().chain(unassociated)));
    }

    if let Some(group) = filters.group {
        let matching = Item::query()
            .has_where(Item::groups, Group::id.eq(group))
            .pluck(Item::id)
            .await?;
        let unassociated = Item::query().doesnt_have(Item::groups).pluck(Item::id).await?;

        query = query.filter(Item::id.is_in(matching.into_iter().chain(unassociated)));
    }

    let mut items = query.get().await?;

    items.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| list_names.get(&a.list_id).cmp(&list_names.get(&b.list_id)))
    });

    let mut results = Vec::with_capacity(items.len());

    for item in items {
        let mut value = serde_json::to_value(&item)?;

        value["list"] = json!({
            "id": item.list_id,
            "name": list_names.get(&item.list_id).expect("item's list is visible"),
        });

        results.push(value);
    }

    Ok(Json(results))
}

/// An audit event with its actor, who is `None` once their account is deleted.
#[derive(serde::Serialize)]
pub struct EventWithActor {
    #[serde(flatten)]
    pub event: ItemEvent,
    pub actor: Option<Person>,
}

pub async fn events(
    Authenticated(user): Authenticated<User>,
    item: Item,
) -> laravel::Result<Json<Vec<EventWithActor>>> {
    visible_item(&item, &user).await?;

    let events = ItemEvent::query()
        .filter(ItemEvent::item_id.eq(item.id))
        .order_by(ItemEvent::id.desc())
        .get()
        .await?;

    let actors = ItemEvent::actors(&events).await?;

    Ok(Json(
        events
            .into_iter()
            .map(|event| EventWithActor {
                actor: actors.get(&event.actor_id).cloned(),
                event,
            })
            .collect(),
    ))
}
