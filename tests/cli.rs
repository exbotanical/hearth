use std::fs;

use assert_cmd::Command;
use tempfile::TempDir;

/// A home directory in which each test runs the binary with only `HOME`, `XDG_CONFIG_HOME`,
/// `PATH`, and a session bus address that nothing listens on.
struct Fixture {
    home: TempDir,
}

impl Fixture {
    fn new(config: Option<&str>) -> Self {
        let fixture = Self {
            home: tempfile::tempdir().unwrap(),
        };
        if let Some(config) = config {
            fs::create_dir_all(fixture.home.path().join("config/hearth")).unwrap();
            fs::write(
                fixture.home.path().join("config/hearth/config.toml"),
                config,
            )
            .unwrap();
        }
        fixture
    }

    fn hearth(&self, args: &[&str], home: bool) -> assert_cmd::assert::Assert {
        let mut command = Command::cargo_bin("hearth").unwrap();
        command
            .current_dir(self.home.path())
            .env_clear()
            .env("XDG_CONFIG_HOME", self.home.path().join("config"))
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}/no-bus", self.home.path().display()),
            )
            .env("PATH", std::env::var_os("PATH").unwrap());
        if home {
            command.env("HOME", self.home.path());
        }
        // A coverage run sets where the instrumented binary writes its profile.
        if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
            command.env("LLVM_PROFILE_FILE", profile);
        }
        command.args(args).assert()
    }
}

#[test]
fn failures_exit_with_status_1_and_usage_errors_with_status_2() {
    let cases = [
        (None, &["list"][..], true, 1),
        (None, &["apply"], true, 1),
        (None, &["list"], false, 1),
        (None, &["--config", "missing.toml", "list"], true, 1),
        (Some("port = 8340"), &["serve"], true, 1),
        (Some("listen = \"0.0.0.0:8340\""), &["serve"], true, 1),
        (None, &["restart"], true, 2),
        (None, &["list", "--yaml"], true, 2),
    ];
    for (config, args, home, code) in cases {
        Fixture::new(config)
            .hearth(args, home)
            .code(code)
            .stdout("");
    }
}
