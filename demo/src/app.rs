use laravel::foundation::ApplicationBuilder;
use laravel::prelude::*;
use laravel::{Application, inertia};
use tranquil_tools_form_builder::FormBuilderServiceProvider;

use crate::http::{HandleInertiaRequests, booking, profile, store_booking, update_profile};

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|providers| {
            providers.add(FormBuilderServiceProvider::new());
        })
        .with_routing(|routing, _| {
            routing.web(|route: &mut Router| {
                route.get("/", async || Redirect::to("/profile"));
                route.get("/profile", profile);
                route.put("/profile", update_profile);
                route.get("/booking", booking);
                route.post("/booking", store_booking);
            });
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
