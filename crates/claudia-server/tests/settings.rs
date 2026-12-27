//! The settings file, `<data>/settings.toml`: the lock times and radius (D3028, D3069), the author's name, and the
//! caps on the listener for devices (D3186).

mod common;

use claudia_core::replication::LockTimes;
use claudia_server::Error;
use claudia_server::connection::ListenerCaps;
use claudia_server::program::Settings;
use common::Scratch;

/// Writes `text` as the settings file in `scratch`, and returns its path.
fn write(scratch: &Scratch, text: &str) -> std::io::Result<std::path::PathBuf> {
    std::fs::create_dir_all(scratch.path())?;
    let path = scratch.path().join("settings.toml");
    std::fs::write(&path, text)?;
    Ok(path)
}

#[test]
fn a_missing_file_is_written_with_the_defaults() {
    let scratch = Scratch::new("settings-default");
    std::fs::create_dir_all(scratch.path()).unwrap();
    let settings = Settings::load(scratch.path()).unwrap();
    assert_eq!(settings.lock_times(), LockTimes::default());
    assert_eq!(settings.radius(), 5);
    assert_eq!(settings.listener_caps(), ListenerCaps::default());
    assert!(settings.listen(), "other devices reach this one from the start (D3212)");
    let written = std::fs::read_to_string(scratch.path().join("settings.toml")).unwrap();
    assert_eq!(
        written,
        "format = 1\nworking_folder = \"\"\nlisten = true\n\n[locks]\nidle = 2\nlongest = 120\npause = 2\nradius = 5\n\n\
         [listener_for_devices]\nopen = 512\nin_hello = 8\n"
    );
    assert_eq!(Settings::load(scratch.path()).unwrap(), settings);
}

#[test]
fn short_times_are_read_for_the_end_to_end_tests() {
    let scratch = Scratch::new("settings-short");
    write(
        &scratch,
        "format = 1\n[locks]\nidle = 1\nlongest = 3\npause = 1\nradius = 2\n",
    )
    .unwrap();
    let settings = Settings::load(scratch.path()).unwrap();
    let times = LockTimes {
        idle: 1,
        longest: 3,
        pause: 1,
    };
    assert_eq!(settings.lock_times(), times);
    assert_eq!(settings.radius(), 2);
}

#[test]
fn a_value_left_out_is_the_default_and_the_file_is_left_as_it_is() {
    let scratch = Scratch::new("settings-partial");
    let text = "format = 1\n[locks]\nidle = 2\n";
    let path = write(&scratch, text).unwrap();
    let settings = Settings::load(scratch.path()).unwrap();
    assert_eq!(settings.lock_times().idle, 2);
    assert_eq!(settings.lock_times().longest, 120);
    assert_eq!(settings.radius(), 5);
    assert_eq!(std::fs::read_to_string(path).unwrap(), text);
}

#[test]
fn a_setting_this_program_does_not_know_is_refused() {
    for text in ["format = 1\ncolour = \"red\"\n", "format = 1\n[locks]\nidel = 2\n"] {
        let scratch = Scratch::new("settings-unknown");
        write(&scratch, text).unwrap();
        let error = Settings::load(scratch.path()).unwrap_err();
        assert!(matches!(error, Error::Corrupt { .. }), "{text}: {error}");
    }
}

#[test]
fn the_working_folder_is_a_whole_path_or_left_to_claudia() {
    let scratch = Scratch::new("settings-working-folder");
    write(&scratch, "format = 1\n").unwrap();
    assert_eq!(Settings::load(scratch.path()).unwrap().working_folder(), None);
    let texts = scratch.path().join("Texts");
    write(
        &scratch,
        &format!("format = 1\nworking_folder = '{}'\n", texts.display()),
    )
    .unwrap();
    assert_eq!(
        Settings::load(scratch.path()).unwrap().working_folder(),
        Some(texts.as_path())
    );
    for folder in ["Texts", "~/Texts"] {
        write(&scratch, &format!("format = 1\nworking_folder = '{folder}'\n")).unwrap();
        let error = Settings::load(scratch.path()).unwrap_err();
        assert!(error.to_string().contains("must be a whole path"), "{error}");
    }
}

#[test]
fn times_that_cannot_work_are_refused() {
    for locks in [
        "idle = 0",
        "pause = 0",
        "radius = 0",
        "longest = 0",
        "idle = 10\nlongest = 9",
        "idle = -1",
    ] {
        let scratch = Scratch::new("settings-invalid");
        write(&scratch, &format!("format = 1\n[locks]\n{locks}\n")).unwrap();
        let error = Settings::load(scratch.path()).unwrap_err();
        assert!(matches!(error, Error::Corrupt { .. }), "{locks}: {error}");
    }
}

#[test]
fn being_reached_by_other_devices_can_be_turned_off() {
    let scratch = Scratch::new("settings-listen");
    write(&scratch, "format = 1\nlisten = false\n").unwrap();
    assert!(!Settings::load(scratch.path()).unwrap().listen());
}

#[test]
fn the_caps_on_the_listener_for_devices_are_read() {
    let scratch = Scratch::new("settings-caps");
    write(
        &scratch,
        "format = 1\n[listener_for_devices]\nopen = 100\nin_hello = 100\n",
    )
    .unwrap();
    let caps = Settings::load(scratch.path()).unwrap().listener_caps();
    assert_eq!((caps.open(), caps.in_hello()), (100, 100));
}

#[test]
fn a_cap_left_out_is_the_default() {
    let scratch = Scratch::new("settings-caps-partial");
    write(&scratch, "format = 1\n[listener_for_devices]\nopen = 10\n").unwrap();
    let caps = Settings::load(scratch.path()).unwrap().listener_caps();
    assert_eq!((caps.open(), caps.in_hello()), (10, 8));
}

#[test]
fn caps_that_would_refuse_every_connection_are_refused() {
    for caps in [
        "open = 0",
        "in_hello = 0",
        "open = 4\nin_hello = 5",
        "open = -1",
        "openn = 4",
    ] {
        let scratch = Scratch::new("settings-caps-invalid");
        write(&scratch, &format!("format = 1\n[listener_for_devices]\n{caps}\n")).unwrap();
        let error = Settings::load(scratch.path()).unwrap_err();
        assert!(matches!(error, Error::Corrupt { .. }), "{caps}: {error}");
    }
}

#[test]
fn equal_idle_and_longest_times_are_allowed() {
    let scratch = Scratch::new("settings-equal");
    write(&scratch, "format = 1\n[locks]\nidle = 9\nlongest = 9\n").unwrap();
    assert_eq!(Settings::load(scratch.path()).unwrap().lock_times().longest, 9);
}

#[test]
fn settings_of_a_newer_format_are_refused() {
    let scratch = Scratch::new("settings-newer");
    write(&scratch, "format = 2\n").unwrap();
    let error = Settings::load(scratch.path()).unwrap_err();
    assert!(matches!(error, Error::NewerFormat { found: 2, .. }), "{error}");
}

/// Must not break: E18.14. Every settings file claudia wrote before users had names in the document has `author_name`: a
/// claudia that refused it would start on no computer it ran on before.
#[test]
fn must_not_break_settings_that_still_name_an_author_are_read_and_left_as_they_are() {
    for name in ["\"\"", "\"Ann Example\"", "7"] {
        let scratch = Scratch::new("settings-author");
        let text = format!("format = 1\nauthor_name = {name}\n[locks]\nidle = 3\n");
        let path = write(&scratch, &text).unwrap();
        let settings = Settings::load(scratch.path()).unwrap();
        assert_eq!(settings.lock_times().idle, 3);
        assert!(!format!("{settings:?}").contains("Ann"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    }
}

#[test]
fn the_working_folder_is_left_out_of_what_is_logged() {
    let scratch = Scratch::new("settings-debug");
    let folder = scratch.path().join("Ann Example");
    write(
        &scratch,
        &format!("format = 1\nworking_folder = '{}'\n", folder.display()),
    )
    .unwrap();
    let settings = Settings::load(scratch.path()).unwrap();
    assert_eq!(settings.working_folder(), Some(folder.as_path()));
    let logged = format!("{settings:?}");
    assert!(logged.contains("Settings") && !logged.contains("Ann"), "{logged}");
    assert!(logged.contains("idle: 2"), "{logged}");
}

#[test]
fn a_settings_file_that_cannot_be_read_is_refused() {
    let scratch = Scratch::new("settings-unreadable");
    std::fs::create_dir_all(scratch.path().join("settings.toml")).unwrap();
    let error = Settings::load(scratch.path()).unwrap_err();
    assert!(matches!(error, Error::Io { .. }), "{error}");
}

#[cfg(unix)]
#[test]
fn a_settings_file_the_program_may_not_read_is_refused_and_kept() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("settings-forbidden");
    let path = write(&scratch, "format = 1\n").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    let result = Settings::load(scratch.path());
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let error = result.unwrap_err();
    assert!(matches!(error, Error::Io { .. }), "{error}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "format = 1\n");
}
