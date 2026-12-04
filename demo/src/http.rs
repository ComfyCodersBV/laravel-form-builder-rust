use laravel::inertia::{self, Page, Props, props};
use laravel::prelude::*;
use tranquil_tools_form_builder::FormDefinition;

use crate::forms::{BookingForm, ProfileForm, ShipmentForm};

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
