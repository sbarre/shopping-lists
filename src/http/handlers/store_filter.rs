use laravel::cookie::Cookie;
use laravel::prelude::*;

use crate::models::Store;

/// The per-device cookie remembering which store you're shopping in.
pub const COOKIE: &str = "store_filter";

#[laravel::input]
#[validate(authenticated)]
pub struct StoreFilter {
    #[validate(required, exists(Store::id))]
    pub store: i64,
}

pub async fn update(Valid(input): Valid<StoreFilter>) -> Redirect {
    Redirect::back().with_cookie(Cookie::new(COOKIE, input.store.to_string()).forever())
}

pub async fn destroy() -> Redirect {
    Redirect::back().without_cookie(COOKIE)
}

/// The remembered store, if the cookie names one that still exists.
pub async fn remembered(request: &Request) -> laravel::Result<Option<i64>> {
    let Some(id) = request.cookie(COOKIE).and_then(|value| value.parse::<i64>().ok()) else {
        return Ok(None);
    };

    Ok(Store::find(id).await?.map(|store| store.id))
}
