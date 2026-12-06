use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::{Created, NoContent};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Sometimes, invalid};

use crate::models::{Group, User};

#[laravel::input(fills = Group)]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct NewGroup {
    #[validate(required, max_length(255), unique(Group::name))]
    pub name: String,
}

#[laravel::input(fills = Group)]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateGroup {
    #[validate(required, max_length(255))]
    #[schemars(with = "Option<String>")]
    pub name: Sometimes<String>,
}

pub async fn index(Authenticated(_user): Authenticated<User>) -> laravel::Result<Json<Vec<Group>>> {
    Ok(Json(Group::query().order_by(db::raw!("lower(name)")).get().await?))
}

pub async fn store(
    Authenticated(_user): Authenticated<User>,
    Valid(input): Valid<NewGroup>,
) -> laravel::Result<Created<Group>> {
    Ok(Created(create!(Group { ..&input }).await?))
}

pub async fn update(
    Authenticated(_user): Authenticated<User>,
    mut group: Group,
    Valid(input): Valid<UpdateGroup>,
) -> laravel::Result<Json<Group>> {
    // Checked here rather than with `unique(.., ignore = route(..))` so the MCP tools, which have no route, can call this.
    if let Some(name) = input.name.present()
        && Group::query()
            .filter(Group::name.eq(name) & Group::id.ne(group.id))
            .exists()
            .await?
    {
        invalid!(name => "The name has already been taken.");
    }

    update!(group { ..&input }).await?;

    Ok(Json(group))
}

pub async fn destroy(Authenticated(_user): Authenticated<User>, group: Group) -> laravel::Result<NoContent> {
    group.delete().await?;

    Ok(NoContent)
}
