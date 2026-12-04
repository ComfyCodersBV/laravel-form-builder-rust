use laravel::foundation::ApplicationBuilder;
use laravel::prelude::*;
use laravel::{Application, inertia};
use tranquil_tools_form_builder::FormBuilderServiceProvider;

use crate::http::{
    HandleInertiaRequests, booking, contact, delete_contact, profile, send_contact, shipment,
    store_booking, store_shipment, update_profile,
};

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
                route.get("/shipment", shipment);
                route.post("/shipment", store_shipment);
                route.get("/contact", contact);
                route.post("/contact", send_contact);
                route.delete("/contact", delete_contact);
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
