//! How every window of the tests signs in (E18.14): protocol 4's hello, under a name and with a password. Tests never
//! write the two themselves, so that what signing in takes changes here alone. The tests inside the crate use this file
//! too; [`new_document`](../new_document/mod.rs) is how a test creates a document without a window.

use serde_json::{Value, json};

/// The parameters of the hello of the user `name`, with `more` in them.
pub(crate) fn hello_of(name: &str, more: &Value) -> Value {
    let mut params = json!({"protocol": 4, "user": name, "password": "Thesis-2027"});
    if let (Some(params), Some(more)) = (params.as_object_mut(), more.as_object()) {
        params.extend(more.clone());
    }
    params
}
