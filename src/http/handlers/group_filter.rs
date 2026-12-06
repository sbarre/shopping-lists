use laravel::cookie::Cookie;
use laravel::prelude::*;

use crate::models::Group;

/// The per-device cookie remembering which group you're shopping for.
pub const COOKIE: &str = "group_filter";

#[laravel::input]
#[validate(authenticated)]
pub struct GroupFilter {
    #[validate(required, exists(Group::id))]
    pub group: i64,
}

pub async fn update(Valid(input): Valid<GroupFilter>) -> Redirect {
    Redirect::back().with_cookie(Cookie::new(COOKIE, input.group.to_string()).forever())
}

pub async fn destroy() -> Redirect {
    Redirect::back().without_cookie(COOKIE)
}

/// The remembered group, if the cookie names one that still exists.
pub async fn remembered(request: &Request) -> laravel::Result<Option<i64>> {
    let Some(id) = request.cookie(COOKIE).and_then(|value| value.parse::<i64>().ok()) else {
        return Ok(None);
    };

    Ok(Group::find(id).await?.map(|group| group.id))
}
