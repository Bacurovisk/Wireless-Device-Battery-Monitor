//! Tests see a registry of their own: a hive file of this process stands in for HKEY_CURRENT_USER, and an
//! empty folder for %LOCALAPPDATA%, so a test never reads or writes what the user of this PC has set.
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, KEY_ALL_ACCESS, RegLoadAppKeyW, RegOverridePredefKey};
use windows::core::HSTRING;

/// Before `main`, so that no test and nothing the test harness starts comes first.
#[used]
#[unsafe(link_section = ".CRT$XCU")]
static FIRST: extern "C" fn() = own_registry;

extern "C" fn own_registry() {
    let temp = std::env::temp_dir();
    // What earlier runs left; that of a run going on is in use and stays.
    for old in std::fs::read_dir(&temp).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("batteryhub-test-user-")) {
        let hive = old.path().join("hive");
        if !hive.exists() || std::fs::remove_file(&hive).is_ok() {
            let _ = std::fs::remove_dir_all(old.path());
        }
    }
    let dir = temp.join(format!("batteryhub-test-user-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let mut key = HKEY::default();
    let done = unsafe {
        std::env::set_var("LOCALAPPDATA", &dir);
        RegLoadAppKeyW(&HSTRING::from(dir.join("hive").as_path()), &mut key, KEY_ALL_ACCESS.0, 0, None).is_ok() && RegOverridePredefKey(HKEY_CURRENT_USER, Some(key)).is_ok()
    };
    if !done {
        eprintln!("the tests have no registry of their own");
        std::process::exit(1);
    }
}

#[test]
fn a_test_does_not_see_the_users_settings() {
    use windows::Win32::System::Registry::RegOpenKeyW;
    assert!(unsafe { RegOpenKeyW(HKEY_CURRENT_USER, &HSTRING::from(r"Control Panel\Desktop"), &mut HKEY::default()) }.is_err());
}
