use laravel::http::client::{self, HttpFake, Request as SentRequest};
use laravel::inertia::{self, Page, Props, props};
use laravel::prelude::*;
use serde_json::json;
use tranquil_tools_form_builder::FormDefinition;

use crate::forms::{BookingForm, ContactForm, ProfileForm, ShipmentForm};

const DEMO_TOKEN: &str = "demo-token";
const SITEVERIFY_URL: &str = "https://www.google.com/recaptcha/api/siteverify";

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, _request: &Request) -> laravel::Result<Props> {
        Ok(props! {})
    }
}

pub async fn profile(request: Request) -> laravel::Result<Page> {
    let form = ProfileForm.render(&request).await?;

    Ok(inertia::render("Profile", props! { form => form }))
}

pub async fn update_profile(request: Request) -> laravel::Result<Redirect> {
    ProfileForm.validate(&request).await?;

    Ok(Redirect::to("/profile"))
}

pub async fn booking(request: Request) -> laravel::Result<Page> {
    let form = BookingForm.render(&request).await?;

    Ok(inertia::render("Booking", props! { form => form }))
}

pub async fn store_booking(request: Request) -> laravel::Result<Redirect> {
    BookingForm.validate(&request).await?;

    Ok(Redirect::to("/booking"))
}

pub async fn shipment(request: Request) -> laravel::Result<Page> {
    let form = ShipmentForm.render(&request).await?;

    Ok(inertia::render("Shipment", props! { form => form }))
}

pub async fn store_shipment(request: Request) -> laravel::Result<Redirect> {
    ShipmentForm.validate_with_files(&request).await?;

    Ok(Redirect::to("/shipment"))
}

pub async fn contact(request: Request) -> laravel::Result<Page> {
    let form = ContactForm.render(&request).await?;

    Ok(inertia::render("Contact", props! { form => form }))
}

pub async fn send_contact(request: Request) -> laravel::Result<Redirect> {
    let _google = fake_google_siteverify();

    ContactForm.validate(&request).await?;

    Ok(Redirect::to("/contact"))
}

pub async fn delete_contact() -> Redirect {
    Redirect::to("/contact")
}

fn fake_google_siteverify() -> HttpFake {
    client::fake().with(SITEVERIFY_URL, |sent: &SentRequest| {
        let known = sent.data()["response"] == DEMO_TOKEN;

        json!({ "success": known, "action": "contact", "score": 0.9 })
    })
}
