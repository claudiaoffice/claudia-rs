//! Do the page's own ways to pick and save a file work in the web view when a native menu starts them, which is no click
//! in the page? `cargo run --example files` prints what WebKit asks the program, and ends.

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gio, glib};
use webkit::prelude::*;

const PAGE: &str = r#"<!doctype html><input type="file" accept=".docx,.odt,application/vnd.oasis.opendocument.text" id="pick"><script>
const say = (what) => document.title = what
document.getElementById('pick').addEventListener('change', async (e) => {
  const file = e.target.files[0]
  say(`picked ${file.name}: ${await file.text()}`)
})
function save() {
  const link = document.createElement('a')
  link.href = URL.createObjectURL(new Blob(['saved words']))
  link.download = 'Thesis.docx'
  say(`the link is ${link.href}`)
  link.click()
}
// As an export does: the device makes the file first.
function saveLater() { setTimeout(save, 3000) }
</script>"#;

fn main() -> glib::ExitCode {
    let application = gtk::Application::builder()
        .application_id("de.claudiaoffice.trial.files")
        .build();
    application.connect_activate(|application| {
        let folder = std::env::temp_dir().join("claudia-files-trial");
        let _ = std::fs::create_dir_all(&folder);
        std::fs::write(folder.join("Letter.odt"), "picked words").unwrap();
        let session = webkit::NetworkSession::new_ephemeral();
        let view = webkit::WebView::builder().network_session(&session).build();
        let window = gtk::ApplicationWindow::builder()
            .application(application)
            .child(&view)
            .build();

        let letter = folder.join("Letter.odt");
        view.connect_run_file_chooser(move |_, request| {
            println!(
                "WebKit asks for a file; filter: {:?}, types: {:?}",
                request.mime_types_filter().is_some(),
                request.mime_types()
            );
            request.select_files(&[letter.to_str().unwrap()]);
            true
        });
        let saved = folder.join("Saved.docx");
        session.connect_download_started(move |_, download| {
            let saved = saved.clone();
            download.connect_decide_destination(move |download, name| {
                let from = download.request().and_then(|request| request.uri());
                println!("WebKit asks where to save {name:?}, from {from:?}");
                // Answered later, as a native dialog is.
                let (download, saved) = (download.clone(), saved.clone());
                glib::timeout_add_local_once(std::time::Duration::from_millis(1500), move || {
                    download.set_allow_overwrite(true);
                    download.set_destination(saved.to_str().unwrap());
                });
                true
            });
            download.connect_finished(|download| {
                let path = download.destination().unwrap_or_default();
                println!("saved: {:?}", std::fs::read_to_string(path.as_str()));
            });
            download.connect_failed(|_, error| println!("not saved: {error}"));
        });
        view.connect_title_notify(|view| println!("the page says: {:?}", view.title()));
        let begun = Rc::new(Cell::new(false));
        view.connect_load_changed(move |view, event| {
            if event == webkit::LoadEvent::Finished && !begun.replace(true) {
                for script in ["document.getElementById('pick').click()", "saveLater()"] {
                    view.evaluate_javascript(script, None, None, None::<&gio::Cancellable>, move |answer| {
                        println!("ran {script}: {:?}", answer.map(|_| ()));
                    });
                }
            }
        });
        view.load_html(PAGE, Some("http://127.0.0.1:8795/"));
        window.present();
        let application = application.clone();
        glib::timeout_add_seconds_local_once(8, move || application.quit());
    });
    application.run()
}
