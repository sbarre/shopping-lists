use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::{Created, NoContent};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::Sometimes;

use crate::http::handlers::{store_filter, users};
use crate::models::{Group, Item, List, Person, Store, User};

fn shared_by_default() -> bool {
    true
}

#[laravel::input(fills = List)]
#[validate(authenticated)]
pub struct NewList {
    #[validate(required, max_length(255))]
    pub name: String,
    #[serde(default = "shared_by_default")]
    pub shared: bool,
    #[fill(skip)]
    #[serde(default)]
    #[validate(prohibited_if(shared, true), each(exists(User::id)))]
    pub visible_to: Vec<i64>,
}

#[laravel::input(fills = List)]
#[validate(authenticated)]
pub struct UpdateList {
    #[validate(required, max_length(255))]
    pub name: Sometimes<String>,
    pub shared: Sometimes<bool>,
    #[fill(skip)]
    #[validate(prohibited_if(shared, true), each(exists(User::id)))]
    pub visible_to: Sometimes<Vec<i64>>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Vec<List>>> {
    let lists = List::query()
        .with(List::visible_to)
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

    list.load(List::visible_to).await?;

    Ok(Created(list))
}

pub async fn show(Authenticated(user): Authenticated<User>, mut list: List) -> laravel::Result<Json<List>> {
    if !list.is_visible_to(&user).await? {
        laravel::abort!(404);
    }

    list.load((
        List::items
            .query(|items| items.order_by(db::raw!("lower(name)")))
            .with((Item::groups, Item::stores)),
        List::visible_to,
    ))
    .await?;

    Ok(Json(list))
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

    Ok(inertia::render("Lists/Create", props! { users }))
}

pub async fn edit_page(Authenticated(user): Authenticated<User>, list: List) -> laravel::Result<Page> {
    if !list.is_visible_to(&user).await? {
        laravel::abort!(404);
    }

    let visible_to = list.visible_to().query().pluck(Person::id).await?;
    let users = other_users(&user).await?;

    Ok(inertia::render(
        "Lists/Edit",
        props! { list, users, "visibleTo" => visible_to },
    ))
}

pub async fn page(Authenticated(user): Authenticated<User>, list: List, request: Request) -> laravel::Result<Page> {
    if !list.is_visible_to(&user).await? {
        laravel::abort!(404);
    }

    let items = list
        .items()
        .order_by(db::raw!("lower(name)"))
        .with((Item::groups, Item::stores))
        .get()
        .await?;

    // The edit sheet assigns groups and stores, so it needs the full lists.
    let groups = Group::query().order_by(db::raw!("lower(name)")).get().await?;
    let stores = Store::query().order_by(db::raw!("lower(name)")).get().await?;

    let store_filter = store_filter::remembered(&request).await?;

    Ok(inertia::render(
        "Lists/Show",
        props! { list, items, groups, stores, "storeFilter" => store_filter },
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
        list.visible_to().sync(visible_to).await?;
    }

    list.load(List::visible_to).await?;

    Ok(Json(list))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, list: List) -> laravel::Result<NoContent> {
    if !list.is_visible_to(&user).await? {
        laravel::abort!(404);
    }

    list.delete().await?;

    Ok(NoContent)
}
