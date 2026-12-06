use laravel::db;
use laravel::inertia::{self, Page, props};

use crate::models::{Group, Store};

pub async fn show() -> laravel::Result<Page> {
    let groups = Group::query().order_by(db::raw!("lower(name)")).get().await?;
    let stores = Store::query().order_by(db::raw!("lower(name)")).get().await?;

    Ok(inertia::render("Settings", props! { groups, stores }))
}
