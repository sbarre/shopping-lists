use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{Person, User};

pub async fn index(Authenticated(_user): Authenticated<User>) -> laravel::Result<Json<Vec<Person>>> {
    Ok(Json(directory().await?))
}

pub async fn directory() -> laravel::Result<Vec<Person>> {
    Person::query()
        .filter(Person::active())
        .order_by(Person::name)
        .get()
        .await
}
