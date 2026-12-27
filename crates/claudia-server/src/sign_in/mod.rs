//! Signing in (Taiga #1215): a name and a password make somebody a user of a document, or it is said why not.

mod new_user;

pub use new_user::{Founder, may_be_chosen, salt_of};
