use laravel::auth::{Auth, Authenticated};
use laravel::hash::Password;
use laravel::http::NoContent;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required)]
    pub password: Password,
}

pub async fn login(auth: Auth<User>, Valid(input): Valid<Login>) -> laravel::Result<NoContent> {
    auth.attempt(&input.email, &input.password).await?;

    Ok(NoContent)
}

pub async fn logout(auth: Auth<User>) -> laravel::Result<NoContent> {
    auth.logout().await?;

    Ok(NoContent)
}

pub async fn me(Authenticated(user): Authenticated<User>) -> Json<User> {
    Json(user)
}

#[laravel::auth::page(login)]
pub async fn show_login() -> Page {
    inertia::render("Auth/Login", props! {})
}

pub async fn authenticate(auth: Auth<User>, Valid(input): Valid<Login>) -> laravel::Result<Redirect> {
    auth.attempt(&input.email, &input.password).await?;

    Ok(Redirect::intended(crate::http::handlers::home::show, ()))
}

pub async fn sign_out(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;

    Ok(Redirect::to("/login"))
}
