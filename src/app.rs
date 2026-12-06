use laravel::cookie::EncryptCookies;
use laravel::foundation::ApplicationBuilder;
use laravel::session::StartSession;
use laravel::{Application, inertia, model};

use crate::http::middleware::{HandleInertiaRequests, authenticate_api_key, example_middleware};
use crate::models::User;
use crate::routes;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_providers(|providers| {
            providers.add(laravel_mcp::McpServiceProvider::new(routes::mcp::register));
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware
                .web(|web| {
                    web.append(inertia::middleware(HandleInertiaRequests))
                        .append(example_middleware);
                })
                .api(|api| {
                    api.prepend(EncryptCookies::default());
                    api.append(StartSession);
                    api.append(authenticate_api_key);
                });
        })
}

pub fn create() -> Application {
    configure().create()
}
