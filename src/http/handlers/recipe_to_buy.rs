use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::http::handlers::{items, recipes};
use crate::models::{Entry, Recipe, User};

/// Marks the recipe's items to buy on its list, putting back any taken off it.
pub async fn store(Authenticated(user): Authenticated<User>, recipe: Recipe) -> laravel::Result<Json<Vec<Entry>>> {
    let list = recipes::list_of(&recipe, &user).await?;

    for mut item in recipe.items().query().get().await? {
        if list.items().joined().find(item.id).await?.is_some() {
            items::set_purchased(&list, &user, &mut item, false).await?;
        } else {
            item.update().purchased(false).await?;
            items::put_on(&list, &user, &item).await?;
        }
    }

    Ok(Json(items::on_list(&list).await?))
}

/// Marks the recipe's items still to buy on its list as bought.
pub async fn destroy(Authenticated(user): Authenticated<User>, recipe: Recipe) -> laravel::Result<Json<Vec<Entry>>> {
    let list = recipes::list_of(&recipe, &user).await?;

    for mut item in recipe.items().query().get().await? {
        if list.items().joined().find(item.id).await?.is_some() {
            items::set_purchased(&list, &user, &mut item, true).await?;
        }
    }

    Ok(Json(items::on_list(&list).await?))
}
