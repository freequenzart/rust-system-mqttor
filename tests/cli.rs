use std::process::{Command, Stdio};

fn executable() -> Command {
    Command::new(env!("CARGO_BIN_EXE_RustSystemMQTTor"))
}

#[test]
fn noninteractive_setup_does_not_create_a_configuration() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("missing/config.toml");
    let output = executable()
        .arg("--config")
        .arg(&path)
        .arg("setup")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!path.exists());
    assert!(!directory.path().join("missing").exists());
}

#[test]
fn headless_start_requires_an_existing_configuration() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("missing/config.toml");
    let output = executable()
        .arg("--config")
        .arg(&path)
        .args(["run", "--headless"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!path.exists());
}

#[test]
fn init_and_check_support_noninteractive_automation() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("config.toml");
    assert!(
        executable()
            .arg("--config")
            .arg(&path)
            .arg("init")
            .output()
            .unwrap()
            .status
            .success()
    );
    let original = std::fs::read(&path).unwrap();
    assert!(
        executable()
            .arg("--config")
            .arg(&path)
            .arg("init")
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(original, std::fs::read(&path).unwrap());
    assert!(
        executable()
            .arg("--config")
            .arg(&path)
            .arg("check")
            .output()
            .unwrap()
            .status
            .success()
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn systemd_signals_reload_and_stop_headless_monitoring() {
    use std::{
        io::{BufRead, BufReader},
        sync::mpsc,
        time::Duration,
    };
    struct Child(std::process::Child);
    impl Drop for Child {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("config.toml");
    assert!(
        executable()
            .arg("--config")
            .arg(&path)
            .arg("init")
            .output()
            .unwrap()
            .status
            .success()
    );
    let mut child = Child(
        executable()
            .arg("--config")
            .arg(&path)
            .args(["run", "--headless"])
            .env("RUNTIME_DIRECTORY", directory.path().join("runtime"))
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let stdout = child.0.stdout.take().unwrap();
    let (sender, receiver) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            if sender.send(line.unwrap()).is_err() {
                break;
            }
        }
    });
    assert!(
        !receiver
            .recv_timeout(Duration::from_secs(10))
            .unwrap()
            .is_empty()
    );
    assert!(!path.with_extension("lock").exists());
    assert!(
        Command::new("kill")
            .args(["-HUP", &child.0.id().to_string()])
            .status()
            .unwrap()
            .success()
    );
    assert!(
        !receiver
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .is_empty()
    );
    assert!(
        !receiver
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .is_empty()
    );
    assert!(
        Command::new("kill")
            .args(["-TERM", &child.0.id().to_string()])
            .status()
            .unwrap()
            .success()
    );
    for _attempt in 0..100 {
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(status.success());
            reader.join().unwrap();
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("SIGTERM did not stop the service within 10 seconds");
}
