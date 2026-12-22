//! `codelore serve`: run the backend HTTP server.

use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::process::ExitCode;

use cl_core::backend_lock;
use cl_core::settings::Resolved;
use cl_core::{Error, Result};
use cl_server::ServerConfig;
use serde_json::json;

/// Environment variable carrying a fixed access token (used in Docker).
pub const TOKEN_ENV: &str = "CODELORE_TOKEN";

/// File in the data directory that tells local clients how to connect.
pub const BACKEND_FILE: &str = "backend.json";

fn random_token() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| Error::external("generating an access token", e))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Tell local clients (the app, the MCP bridge) where the backend listens.
fn publish(data_dir: &Path, addr: SocketAddr, token: &str) -> Result<()> {
    std::fs::create_dir_all(data_dir).map_err(|e| Error::io(data_dir, e))?;
    let host = if addr.ip().is_unspecified() {
        "127.0.0.1".to_string()
    } else {
        addr.ip().to_string()
    };
    let body = json!({
        "url": format!("http://{host}:{}", addr.port()),
        "token": token,
        "pid": std::process::id(),
    });
    let path = data_dir.join(BACKEND_FILE);
    std::fs::write(&path, body.to_string() + "\n").map_err(|e| Error::io(path, e))
}

/// Whether the connection file `text` was written by the process `pid`.
fn names_process(text: &str, pid: u32) -> bool {
    serde_json::from_str::<serde_json::Value>(text)
        .is_ok_and(|file| file["pid"].as_u64() == Some(u64::from(pid)))
}

/// Delete the connection file, if it is still this backend's. A backend
/// asked to stop first finishes its running requests; a client that finds it
/// not listening may by then have started the next backend, whose file must
/// stay.
fn withdraw(data_dir: &Path) {
    let path = data_dir.join(BACKEND_FILE);
    let ours =
        std::fs::read_to_string(&path).is_ok_and(|text| names_process(&text, std::process::id()));
    if ours {
        let _ = std::fs::remove_file(path);
    }
}

/// Take the lock that keeps one backend to the data directory
/// (`cl_core::backend_lock`), before anything of the backend runs: before it
/// tidies the settings, before it binds. The backend holds it for as long as
/// it runs. When another backend holds it, say so and give the status its
/// client knows ([`backend_lock::HELD_EXIT`]): the client then uses that one.
pub fn lock() -> std::result::Result<backend_lock::Lock, ExitCode> {
    let data_dir = cl_core::paths::data_dir();
    lock_in(&data_dir).map_err(|refused| match refused {
        backend_lock::Refused::Held => {
            let message = format!(
                "another CodeLore backend already serves {}; this one exits and its clients use that one",
                data_dir.display()
            );
            log::warn!("{message}");
            eprintln!("error: {message}");
            ExitCode::from(backend_lock::HELD_EXIT)
        }
        backend_lock::Refused::Failed(e) => {
            log::error!("the backend stopped: {e}");
            ExitCode::FAILURE
        }
    })
}

fn lock_in(data_dir: &Path) -> std::result::Result<backend_lock::Lock, backend_lock::Refused> {
    backend_lock::acquire(data_dir)
}

/// The secrets the environment gives the backend, each read under its
/// `CODELORE_` name, else its legacy `CODEWIKI_` one.
struct Named {
    token: Option<String>,
    webhook_secret: Option<String>,
}

impl Named {
    fn from_env(env: impl Fn(&str) -> Option<String>) -> Self {
        Self {
            token: cl_core::env::var_with("TOKEN", &env),
            webhook_secret: cl_core::env::var_with("WEBHOOK_SECRET", &env),
        }
    }
}

pub fn run(host: IpAddr, port: u16) -> Result<()> {
    let data_dir = cl_core::paths::data_dir();
    let named = Named::from_env(cl_core::settings::process_env);
    let token = match named.token {
        Some(token) => token,
        // Listening beyond this machine with a token nobody chose would leave
        // the operator unable to connect, and tempts disabling auth.
        None if !host.is_loopback() => {
            return Err(Error::invalid(format!(
                "set {TOKEN_ENV} to listen on {host}; a token is required off loopback"
            )));
        }
        None => random_token()?,
    };
    let config = ServerConfig {
        data_dir: data_dir.clone(),
        token: token.clone(),
        webhook_secret: named.webhook_secret,
        // Only a client on this machine may change the settings.
        settings_writable: host.is_loopback(),
        env: cl_core::settings::process_env,
        host: cl_server::Host::default(),
    };
    // The AI writer CodeLore once called itself is gone. Its settings, an
    // API key among them, leave the file; a variable still set for it gets
    // a line in the log, since whoever set it expects an effect.
    match cl_core::settings::drop_retired(&data_dir) {
        Ok(true) => log::info!(
            "removed the settings of the built-in AI writer from settings.json: a coding agent writes the notes now"
        ),
        Ok(false) => {}
        Err(e) => log::warn!("could not remove the old AI writer's settings: {e}"),
    }
    // The built-in embedding model is gone too: a saved choice of it moves to
    // `local`, and its downloaded models are deleted.
    match cl_core::settings::retire_builtin(&data_dir) {
        Ok(done) => {
            if done.provider {
                log::info!("moved the removed built-in embedder to local");
            }
            if let Some(bytes) = done.freed {
                log::info!("deleted the built-in models, {} MB", bytes / 1_000_000);
            }
        }
        Err(e) => log::warn!("could not move off the removed built-in embedder: {e}"),
    }
    for variable in cl_core::settings::retired_in_use(cl_core::settings::process_env) {
        log::warn!(
            "{variable} is set, but CodeLore no longer reads it; the variable has no effect"
        );
    }
    // The settings in effect, so that the first line of the log names the
    // embedder the backend really uses.
    let settings = Resolved::load(&data_dir);
    cl_wiki::semantic::configure(&settings);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| Error::external("starting the async runtime", e))?;
    let served = runtime.block_on(async move {
        let shutdown = async {
            let _ = tokio::signal::ctrl_c().await;
        };
        cl_server::serve(
            config,
            SocketAddr::new(host, port),
            |bound| {
                publish(&data_dir, bound, &token)?;
                log::info!(
                    "codelore backend listening on http://{bound}; data in {}; embedder: {}",
                    data_dir.display(),
                    cl_wiki::semantic::embedder().map_or("none".into(), |e| e.name())
                );
                Ok(())
            },
            shutdown,
        )
        .await?;
        // Leave no stale connection file behind.
        withdraw(&data_dir);
        log::info!("codelore backend stopped");
        Ok(())
    });
    // A job's batch may still be with the embedder, in a blocking task that
    // only ends when the server answers. Dropping the runtime would wait for
    // it; Quit waits five seconds at most.
    runtime.shutdown_timeout(std::time::Duration::from_secs(5));
    served
}

#[cfg(test)]
mod tests {
    use super::{Named, lock_in, names_process};
    use cl_core::backend_lock::Refused;

    #[test]
    fn the_token_and_the_webhook_secret_are_read_under_both_names() {
        let env = |vars: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                vars.iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| value.to_string())
            }
        };
        let old = Named::from_env(env(&[
            ("CODEWIKI_TOKEN", "old-token"),
            ("CODEWIKI_WEBHOOK_SECRET", "old-secret"),
        ]));
        assert_eq!(old.token.as_deref(), Some("old-token"));
        assert_eq!(old.webhook_secret.as_deref(), Some("old-secret"));
        let both = Named::from_env(env(&[
            ("CODELORE_TOKEN", "new-token"),
            ("CODEWIKI_TOKEN", "old-token"),
            ("CODELORE_WEBHOOK_SECRET", ""),
        ]));
        assert_eq!(both.token.as_deref(), Some("new-token"));
        assert_eq!(both.webhook_secret, None);
    }

    #[test]
    fn a_connection_file_belongs_to_the_process_it_names() {
        let file = r#"{"url":"http://127.0.0.1:51051","token":"t","pid":4760}"#;
        assert!(names_process(file, 4760));
        // The next backend has written the file since: it is not ours to delete.
        assert!(!names_process(file, 4761));
        assert!(!names_process("not json", 4760));
        assert!(!names_process(r#"{"url":"http://127.0.0.1:1"}"#, 4760));
    }

    #[test]
    fn a_second_backend_on_one_data_directory_is_refused_until_the_first_ends() {
        let data = tempfile::tempdir().unwrap();
        let first = lock_in(data.path()).unwrap();
        assert!(matches!(lock_in(data.path()), Err(Refused::Held)));
        drop(first);
        assert!(lock_in(data.path()).is_ok());
    }
}
