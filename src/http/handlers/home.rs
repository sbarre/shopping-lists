use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use crate::http::handlers::recipes;
use crate::models::{List, User};

#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let mut lists = Vec::new();

    for list in List::query()
        .filter(List::active())
        .with_count(List::items)
        .order_by(List::id.desc())
        .get()
        .await?
    {
        if list.is_visible_to(&user).await? {
            lists.push(list);
        }
    }

    let recipes = recipes::visible(&user).await?;

    Ok(inertia::render("Home", props! { lists, recipes }))
}
