use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::{Created, NoContent};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::Sometimes;

use crate::models::{Store, User};

#[laravel::input(fills = Store)]
#[validate(authenticated)]
pub struct NewStore {
    #[validate(required, max_length(255), unique(Store::name))]
    pub name: String,
}

#[laravel::input(fills = Store)]
#[validate(authenticated)]
pub struct UpdateStore {
    #[validate(required, max_length(255), unique(Store::name, ignore = route("store")))]
    pub name: Sometimes<String>,
}

pub async fn index(Authenticated(_user): Authenticated<User>) -> laravel::Result<Json<Vec<Store>>> {
    Ok(Json(Store::query().order_by(db::raw!("lower(name)")).get().await?))
}

pub async fn store(
    Authenticated(_user): Authenticated<User>,
    Valid(input): Valid<NewStore>,
) -> laravel::Result<Created<Store>> {
    Ok(Created(create!(Store { ..&input }).await?))
}

pub async fn update(
    Authenticated(_user): Authenticated<User>,
    mut store: Store,
    Valid(input): Valid<UpdateStore>,
) -> laravel::Result<Json<Store>> {
    update!(store { ..&input }).await?;

    Ok(Json(store))
}

pub async fn destroy(Authenticated(_user): Authenticated<User>, store: Store) -> laravel::Result<NoContent> {
    store.delete().await?;

    Ok(NoContent)
}
