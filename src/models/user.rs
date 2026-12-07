use laravel::auth::{Authenticatable, RememberToken};
use laravel::db::Condition;
use laravel::hash::PasswordHash;
use laravel::model::{Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::status;

#[model(hooks)]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    /// Authenticates API requests as this user via `Authorization: Bearer`.
    #[default]
    pub api_key: String,
    #[serde(skip)]
    #[default]
    pub status: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl User {
    /// Not deleted.
    pub fn active() -> Condition {
        User::status.eq(status::ACTIVE)
    }
}

impl Hooks for User {
    async fn creating(user: &mut Draft<Self>) -> laravel::Result<()> {
        if user.get(User::api_key).is_none() {
            user.set(User::api_key, laravel::str::random(40));
        }

        Ok(())
    }
}

/// How users appear to each other: a name, never an email.
#[model(table = "users")]
pub struct Person {
    pub id: i64,
    pub name: String,
    #[serde(skip)]
    #[default]
    pub status: i32,
}

impl Person {
    /// Not deleted.
    pub fn active() -> Condition {
        Person::status.eq(status::ACTIVE)
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}
