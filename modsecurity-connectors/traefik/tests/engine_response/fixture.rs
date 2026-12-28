// SPDX-License-Identifier: Apache-2.0
use std::{
    fs::{self, DirBuilder, File},
    os::unix::{fs::DirBuilderExt, net::UnixStream},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    thread::sleep,
    time::{Duration, Instant},
};

pub(super) struct Service {
    child: Child,
    pub(super) root: PathBuf,
    socket: PathBuf,
}

impl Service {
    pub(super) fn start(settings: &str, rules: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "mr-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        DirBuilder::new().mode(0o700).create(&root).unwrap();
        let socket = root.join("e.sock");
        let rules_path = root.join("rules.conf");
        fs::write(&rules_path, rules).unwrap();
        let config = root.join("runtime.conf");
        fs::write(
            &config,
            format!(
                "rules_file={}\nevent_path={}\n{settings}\n",
                rules_path.display(),
                root.join("events.jsonl").display()
            ),
        )
        .unwrap();
        let child = Command::new(env!("CARGO_BIN_EXE_traefik_engine_service"))
            .args(["--serve", "--config"])
            .arg(config)
            .arg("--socket")
            .arg(&socket)
            .args([
                "--max-connections",
                "1",
                "--run-id",
                "mse1-response-fixture",
            ])
            .env_remove("TRAEFIK_ENGINE_RULES_FILE")
            .env_remove("TRAEFIK_ENGINE_SOCKET")
            .env_remove("TRAEFIK_ENGINE_PHASE4_MODE")
            .stdin(Stdio::null())
            .stdout(File::create(root.join("stdout")).unwrap())
            .stderr(File::create(root.join("stderr")).unwrap())
            .spawn()
            .unwrap();
        let mut service = Self {
            child,
            root,
            socket,
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        while !service.socket.exists()
            || !fs::read_to_string(service.root.join("stdout")).is_ok_and(|output| {
                output
                    .lines()
                    .any(|line| line == "traefik_engine_service=ready")
            })
        {
            assert!(
                service.child.try_wait().unwrap().is_none(),
                "service startup"
            );
            assert!(Instant::now() < deadline, "service readiness deadline");
            sleep(Duration::from_millis(2));
        }
        service
    }

    pub(super) fn connect(&self) -> UnixStream {
        let stream = UnixStream::connect(&self.socket).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        stream
    }

    pub(super) fn stopped(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert!(status.success(), "service normal exit");
                break;
            }
            assert!(Instant::now() < deadline, "service cleanup deadline");
            sleep(Duration::from_millis(2));
        }
        assert!(!self.socket.exists());
    }

    pub(super) fn finished(&mut self, id: &str) {
        self.stopped();
        self.check_cleanup(id);
        let rows = fs::read_to_string(self.root.join("events.jsonl")).unwrap();
        assert!(rows.contains("\"cleanup_reason\":\"normal\""));
    }

    pub(super) fn check_cleanup(&self, id: &str) {
        let rows = fs::read_to_string(self.root.join("events.jsonl")).unwrap();
        assert_eq!(rows.matches("\"event\":\"transaction_cleanup\"").count(), 1);
        let identity = format!("\"transaction_id\":\"{id}\"");
        assert!(rows.lines().all(|line| line.contains(&identity)));
        assert!(rows.contains("\"integration_mode\":\"native-traefik-middleware\""));
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
        // Task-owned private fixtures remain available with failed attempts.
    }
}
