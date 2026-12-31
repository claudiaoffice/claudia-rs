//! What is GTK's: the application, its windows and their pages. It carries out what the other modules decide.

mod application;
mod automation;
mod page;
mod window;

pub use application::run;
