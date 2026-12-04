use laravel::Application;
use laravel::http::client::Attachment;
use laravel::http::{Json, Request};
use laravel::testing::prelude::*;
use serde_json::{Map, Value, json};
use tranquil_tools_form_builder::{
    CurrentFile, File, Files, FormConfig, FormDefinition, Repeater, Text, ValidatedForm,
};

const PNG: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, b'I', b'H', b'D', b'R', 0, 0, 0,
    1, 0, 0, 0, 1, 8, 2, 0, 0, 0,
];
const PDF: &[u8] = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n1 0 obj\n<<>>\nendobj\ntrailer\n<<>>\n%%EOF\n";

struct DocumentForm;

impl FormDefinition for DocumentForm {
    fn form(&self) -> FormConfig {
        FormConfig::new()
            .field(
                File::make("avatar")
                    .required(true)
                    .accept(["image/png"])
                    .rules(["max:1"]),
            )
            .field(Files::make("attachments").file_rules(["file", "mimes:pdf"]))
            .field(
                Repeater::make("rows")
                    .field(Text::make("name").required(true))
                    .field(File::make("photo").accept(["image/png"])),
            )
    }
}

fn described(validated: &ValidatedForm) -> Value {
    let files: Map<String, Value> = validated
        .files()
        .iter()
        .map(|(path, file)| (path.clone(), Value::String(file.client_name().to_owned())))
        .collect();

    json!({ "values": validated.values(), "files": files })
}

async fn upload(request: Request) -> laravel::Result<Json<Value>> {
    let validated = DocumentForm.validate_with_files(&request).await?;

    Ok(Json(described(&validated)))
}

fn app() -> Application {
    Application::configure()
        .for_testing("./")
        .with_routing(|routing, _| {
            routing.routes(|route| {
                route.post("/documents", upload);
            });
        })
        .create()
}

#[laravel::test(app = app)]
async fn uploaded_files_are_validated_and_returned_apart_from_the_values(app: Application) {
    app.post("/documents")
        .header("Accept", "application/json")
        .attach("avatar", Attachment::from_data(PNG, "me.png"))
        .attach("attachments[0]", Attachment::from_data(PDF, "offer.pdf"))
        .attach("attachments[1]", Attachment::from_data(PDF, "terms.pdf"))
        .attach("rows[0][photo]", Attachment::from_data(PNG, "barrel.png"))
        .form([("rows[0][name]", "First"), ("rows[1][name]", "Second")])
        .await
        .assert_ok()
        .assert_exact_json(json!({
            "values": { "rows": [{ "name": "First" }, { "name": "Second" }] },
            "files": {
                "avatar": "me.png",
                "attachments.0": "offer.pdf",
                "attachments.1": "terms.pdf",
                "rows.0.photo": "barrel.png",
            },
        }));
}

#[laravel::test(app = app)]
async fn a_file_of_the_wrong_type_or_size_is_rejected_by_its_contents(app: Application) {
    let large_png = [PNG, &[0u8; 2048]].concat();

    app.post("/documents")
        .header("Accept", "application/json")
        .attach("avatar", Attachment::from_data(PDF, "me.png"))
        .attach("attachments[0]", Attachment::from_data(PDF, "offer.pdf"))
        .attach("attachments[1]", Attachment::from_data(PNG, "terms.pdf"))
        .attach(
            "rows[0][photo]",
            Attachment::from_data(large_png, "barrel.png"),
        )
        .form([("rows[0][name]", "")])
        .await
        .assert_status(422)
        .assert_exact_json(json!({
            "message": "The avatar field must be a file of type: image/png. (and 2 more errors)",
            "errors": {
                "avatar": ["The avatar field must be a file of type: image/png."],
                "attachments.1": ["The attachments.1 field must be a file of type: pdf."],
                "rows.0.name": ["The rows.0.name field is required."],
            },
        }));

    app.post("/documents")
        .header("Accept", "application/json")
        .attach(
            "avatar",
            Attachment::from_data([PNG, &[0u8; 2048]].concat(), "me.png"),
        )
        .await
        .assert_status(422)
        .assert_exact_json(json!({
            "message": "The avatar field must not be greater than 1 kilobytes.",
            "errors": {
                "avatar": ["The avatar field must not be greater than 1 kilobytes."],
            },
        }));
}

#[laravel::test(app = app)]
async fn a_required_file_is_missing_without_an_upload(app: Application) {
    app.post("/documents")
        .header("Accept", "application/json")
        .attach("attachments[0]", Attachment::from_data(PDF, "offer.pdf"))
        .await
        .assert_status(422)
        .assert_exact_json(json!({
            "message": "The avatar field is required.",
            "errors": { "avatar": ["The avatar field is required."] },
        }));
}

#[laravel::test(app = app)]
async fn a_precognitive_check_names_a_repeater_row_by_its_index_or_a_wildcard(app: Application) {
    let rows = json!({ "avatar": null, "rows": [{ "name": "" }, { "name": "" }] });

    app.post("/documents")
        .header("Precognition", "true")
        .header("Precognition-Validate-Only", "rows.1.name")
        .json(rows.clone())
        .await
        .assert_status(422)
        .assert_exact_json(json!({
            "message": "The rows.1.name field is required.",
            "errors": { "rows.1.name": ["The rows.1.name field is required."] },
        }));

    app.post("/documents")
        .header("Precognition", "true")
        .header("Precognition-Validate-Only", "rows.*.name")
        .json(rows)
        .await
        .assert_status(422)
        .assert_exact_json(json!({
            "message": "The rows.0.name field is required. (and 1 more error)",
            "errors": {
                "rows.0.name": ["The rows.0.name field is required."],
                "rows.1.name": ["The rows.1.name field is required."],
            },
        }));
}

#[test]
fn the_removed_keys_are_the_current_files_the_request_names() {
    let form = FormConfig::make([Files::make("attachments")
        .current_files([
            CurrentFile::new().key("a").name("a.pdf"),
            CurrentFile::new().key("b").name("b.pdf"),
        ])
        .removable(true)]);
    let single = FormConfig::make([File::make("avatar").current("/a.jpg").removable(true)]);
    let input = |value: Value| match value {
        Value::Object(input) => input,
        _ => unreachable!(),
    };

    let requested = input(json!({ "remove_attachments": ["b", "unknown", ["a"]] }));

    assert_eq!(form.removed_keys("attachments", &requested), ["b"]);
    assert!(form.removal_requested("attachments", &requested));
    assert!(!form.removal_requested("attachments", &input(json!({ "remove_attachments": "1" }))));
    assert!(
        form.removed_keys("attachments", &input(json!({})))
            .is_empty()
    );

    let flagged = input(json!({ "remove_avatar": "1" }));

    assert!(single.removal_requested("avatar", &flagged));
    assert!(single.removed_keys("avatar", &flagged).is_empty());
}
