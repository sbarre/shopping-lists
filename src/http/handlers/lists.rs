use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::{Created, NoContent};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::Sometimes;

use crate::http::handlers::{group_filter, items, recipes, store_filter, users};
use crate::models::{Group, List, Person, Store, User, status};

fn shared_by_default() -> bool {
    true
}

#[laravel::input(fills = List)]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct NewList {
    #[validate(required, max_length(255))]
    pub name: String,
    #[serde(default = "shared_by_default")]
    pub shared: bool,
    #[fill(skip)]
    #[serde(default)]
    #[validate(prohibited_if(shared, true), each(exists(User::id)))]
    pub visible_to: Vec<i64>,
    #[fill(skip)]
    #[serde(default)]
    #[validate(each(exists(Group::id)))]
    pub groups: Vec<i64>,
    #[fill(skip)]
    #[serde(default)]
    #[validate(each(exists(Store::id)))]
    pub stores: Vec<i64>,
}

#[laravel::input(fills = List)]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateList {
    #[validate(required, max_length(255))]
    #[schemars(with = "Option<String>")]
    pub name: Sometimes<String>,
    #[schemars(with = "Option<bool>")]
    pub shared: Sometimes<bool>,
    #[fill(skip)]
    #[validate(prohibited_if(shared, true), each(exists(User::id)))]
    #[schemars(with = "Option<Vec<i64>>")]
    pub visible_to: Sometimes<Vec<i64>>,
    #[fill(skip)]
    #[validate(each(exists(Group::id)))]
    #[schemars(with = "Option<Vec<i64>>")]
    pub groups: Sometimes<Vec<i64>>,
    #[fill(skip)]
    #[validate(each(exists(Store::id)))]
    #[schemars(with = "Option<Vec<i64>>")]
    pub stores: Sometimes<Vec<i64>>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Vec<List>>> {
    let lists = List::query()
        .filter(List::active())
        .with((
            List::visible_to.query(|people| people.filter(Person::active())),
            List::groups.query(|groups| groups.order_by(db::raw!("lower(name)"))),
            List::stores.query(|stores| stores.order_by(db::raw!("lower(name)"))),
        ))
        .with_count(List::items)
        .order_by(List::id.desc())
        .get()
        .await?;

    let mut visible = Vec::new();

    for list in lists {
        if list.is_visible_to(&user).await? {
            visible.push(list);
        }
    }

    Ok(Json(visible))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewList>,
) -> laravel::Result<Created<List>> {
    let mut list = create!(List {
        created_by: user.id,
        ..&input
    })
    .await?;

    if !input.shared {
        list.visible_to().sync(&input.visible_to).await?;
    }

    list.groups().sync(&input.groups).await?;
    list.stores().sync(&input.stores).await?;

    load_details(&mut list).await?;

    Ok(Created(list))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    mut list: List,
) -> laravel::Result<Json<serde_json::Value>> {
    if !list.is_visible_to(&user).await? {
        laravel::abort!(404);
    }

    load_details(&mut list).await?;

    let mut body = serde_json::to_value(&list)?;
    body["items"] = serde_json::to_value(items::on_list(&list).await?)?;

    Ok(Json(body))
}

/// Everything a list response carries besides its items.
async fn load_details(list: &mut List) -> laravel::Result<()> {
    list.load((
        List::visible_to.query(|people| people.filter(Person::active())),
        List::groups.query(|groups| groups.order_by(db::raw!("lower(name)"))),
        List::stores.query(|stores| stores.order_by(db::raw!("lower(name)"))),
    ))
    .await
}

/// Every group and store, for the list forms to choose from.
async fn all_groups_and_stores() -> laravel::Result<(Vec<Group>, Vec<Store>)> {
    Ok((
        Group::query().order_by(db::raw!("lower(name)")).get().await?,
        Store::query().order_by(db::raw!("lower(name)")).get().await?,
    ))
}

/// The household users available for restrictions, excluding the current one.
async fn other_users(user: &User) -> laravel::Result<Vec<Person>> {
    Ok(users::directory()
        .await?
        .into_iter()
        .filter(|other| other.id != user.id)
        .collect())
}

pub async fn create_page(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let users = other_users(&user).await?;
    let (groups, stores) = all_groups_and_stores().await?;

    Ok(inertia::render("Lists/Create", props! { users, groups, stores }))
}

pub async fn edit_page(Authenticated(user): Authenticated<User>, list: List) -> laravel::Result<Page> {
    if !list.is_visible_to(&user).await? {
        laravel::abort!(404);
    }

    let visible_to = list
        .visible_to()
        .query()
        .filter(Person::active())
        .pluck(Person::id)
        .await?;
    let group_ids = list.groups().query().pluck(Group::id).await?;
    let store_ids = list.stores().query().pluck(Store::id).await?;
    let users = other_users(&user).await?;
    let (groups, stores) = all_groups_and_stores().await?;

    Ok(inertia::render(
        "Lists/Edit",
        props! {
            list,
            users,
            groups,
            stores,
            "visibleTo" => visible_to,
            "groupIds" => group_ids,
            "storeIds" => store_ids,
        },
    ))
}

pub async fn page(Authenticated(user): Authenticated<User>, list: List, request: Request) -> laravel::Result<Page> {
    if !list.is_visible_to(&user).await? {
        laravel::abort!(404);
    }

    let items = items::on_list(&list).await?;

    // What this list offers the edit sheet and the store filter...
    let groups = list.groups().query().order_by(db::raw!("lower(name)")).get().await?;
    let stores = list.stores().query().order_by(db::raw!("lower(name)")).get().await?;

    let recipes = recipes::on_list(&list).await?;

    let store_filter = store_filter::remembered(&request).await?;
    let group_filter = group_filter::remembered(&request).await?;

    Ok(inertia::render(
        "Lists/Show",
        props! {
            list,
            items,
            groups,
            stores,
            recipes,
            "storeFilter" => store_filter,
            "groupFilter" => group_filter,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut list: List,
    Valid(input): Valid<UpdateList>,
) -> laravel::Result<Json<List>> {
    if !list.is_visible_to(&user).await? {
        laravel::abort!(404);
    }

    update!(list { ..&input }).await?;

    if let Some(visible_to) = input.visible_to.present() {
        // Deleted members aren't shown to edit, so keep them for a restore.
        let mut ids: Vec<i64> = list
            .visible_to()
            .query()
            .filter(Person::status.eq(status::DELETED))
            .pluck(Person::id)
            .await?;
        ids.extend(visible_to);
        list.visible_to().sync(&ids).await?;
    }

    if let Some(groups) = input.groups.present() {
        list.groups().sync(groups).await?;
    }

    if let Some(stores) = input.stores.present() {
        list.stores().sync(stores).await?;
    }

    load_details(&mut list).await?;

    Ok(Json(list))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, mut list: List) -> laravel::Result<NoContent> {
    if !list.is_visible_to(&user).await? {
        laravel::abort!(404);
    }

    update!(list {
        status: status::DELETED
    })
    .await?;

    Ok(NoContent)
}
