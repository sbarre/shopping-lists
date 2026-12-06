use laravel::console::{Console, command};
use laravel::model::{create, update};

use crate::models::{List, User};

/// Create a user.
#[command("user:create")]
pub async fn create_user(console: &mut Console) -> laravel::Result<u8> {
    let name = console.ask("What is the user's name?").required(true).await?;
    let email = console.ask("What is their email address?").required(true).await?;

    if User::query().filter(User::email.eq(&email)).exists().await? {
        console.error(format!("A user with the email `{email}` already exists."));

        return Ok(1);
    }

    let password = console.password("Choose a password").required(true).await?;

    create!(User {
        name: &name,
        email: &email,
        password: &password,
    })
    .await?;

    console.success("User created.");

    Ok(0)
}

/// Set a user's password.
#[command("user:password")]
pub async fn set_password(
    /// The email of the user whose password to set.
    email: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(mut user) = User::first_where(User::email.eq(&email)).await? else {
        console.error(format!("No user with the email `{email}`."));

        return Ok(1);
    };

    let password = console.password("Choose a new password").required(true).await?;

    update!(user { password: &password }).await?;

    console.success("Password updated.");

    Ok(0)
}

/// Delete a user.
#[command("user:delete")]
pub async fn delete_user(
    /// The email of the user to delete.
    email: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(user) = User::first_where(User::email.eq(&email)).await? else {
        console.error(format!("No user with the email `{email}`."));

        return Ok(1);
    };

    let owned_lists = List::query().filter(List::created_by.eq(user.id)).count().await?;

    if owned_lists > 0 {
        console.error(format!(
            "This user still owns {owned_lists} list(s). Delete or reassign those lists first."
        ));

        return Ok(1);
    }

    if !console.confirm("Delete this user?").default(false).await? {
        return Ok(0);
    }

    user.delete().await?;

    console.success("User deleted.");

    Ok(0)
}
