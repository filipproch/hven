use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, UNIX_EPOCH},
};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::errors::CliError;

const APP_NAME: &str = "hven";
const DIR_MODE: u32 = 0o700;
const DEFAULT_TTL_SECONDS: u64 = 15 * 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentPaths {
    pub runtime_dir: PathBuf,
    pub socket_path: PathBuf,
}

impl AgentPaths {
    pub fn from_system() -> Result<Self, CliError> {
        if let Some(runtime_dir) = std::env::var_os("XDG_RUNTIME_DIR") {
            let runtime_dir = PathBuf::from(runtime_dir).join(APP_NAME);
            return Ok(Self {
                socket_path: runtime_dir.join("agent.sock"),
                runtime_dir,
            });
        }

        let dirs = ProjectDirs::from("", "", APP_NAME)
            .ok_or_else(|| CliError::Validation("unable to resolve XDG directories".to_string()))?;
        let runtime_dir = dirs.data_local_dir().join("agent");

        Ok(Self {
            socket_path: runtime_dir.join("agent.sock"),
            runtime_dir,
        })
    }

    pub fn ensure_runtime_dir(&self) -> Result<(), CliError> {
        fs::create_dir_all(&self.runtime_dir)?;
        #[cfg(unix)]
        fs::set_permissions(&self.runtime_dir, fs::Permissions::from_mode(DIR_MODE))?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreSnapshot {
    pub len: u64,
    pub modified_unix_seconds: i64,
    pub modified_subsec_nanos: u32,
}

impl StoreSnapshot {
    pub fn from_path(path: &Path) -> Result<Self, CliError> {
        let metadata = fs::metadata(path)?;
        let modified = metadata.modified()?;
        let since_epoch = modified
            .duration_since(UNIX_EPOCH)
            .map_err(|_| CliError::Validation("store timestamp predates unix epoch".to_string()))?;

        Ok(Self {
            len: metadata.len(),
            modified_unix_seconds: since_epoch.as_secs() as i64,
            modified_subsec_nanos: since_epoch.subsec_nanos(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnlockedEnvStatus {
    pub env: String,
    pub expires_at_unix_seconds: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentRequest {
    Unlock {
        store_key: String,
        env: String,
        vars: BTreeMap<String, String>,
        ttl_seconds: u64,
        store_snapshot: StoreSnapshot,
    },
    LockEnv {
        store_key: String,
        env: String,
    },
    LockAll,
    Status {
        store_key: String,
    },
    GetEnvForRun {
        store_key: String,
        env: String,
        store_snapshot: StoreSnapshot,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentResponse {
    Ok,
    Status {
        unlocked_envs: Vec<UnlockedEnvStatus>,
    },
    EnvVars {
        env: String,
        vars: BTreeMap<String, String>,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Clone)]
pub struct AgentHandle {
    shutdown: Arc<AtomicBool>,
}

impl AgentHandle {
    pub fn shutdown(&self) {
        self.shutdown.store(true, Ordering::SeqCst);
    }
}

#[derive(Debug, Default)]
pub struct AgentState {
    unlocked: BTreeMap<String, BTreeMap<String, UnlockedEnv>>,
}

#[derive(Debug, Clone)]
struct UnlockedEnv {
    vars: BTreeMap<String, String>,
    expires_at: OffsetDateTime,
    store_snapshot: StoreSnapshot,
}

impl AgentState {
    pub fn unlock(
        &mut self,
        store_key: String,
        env: String,
        vars: BTreeMap<String, String>,
        ttl_seconds: Option<u64>,
        store_snapshot: StoreSnapshot,
    ) {
        self.prune_expired();
        let expires_at = OffsetDateTime::now_utc()
            + time::Duration::seconds(ttl_seconds.unwrap_or(DEFAULT_TTL_SECONDS) as i64);
        self.unlocked.entry(store_key).or_default().insert(
            env,
            UnlockedEnv {
                vars,
                expires_at,
                store_snapshot,
            },
        );
    }

    pub fn lock_env(&mut self, store_key: &str, env: &str) -> bool {
        self.prune_expired();
        self.unlocked
            .get_mut(store_key)
            .map(|entries| entries.remove(env).is_some())
            .unwrap_or(false)
    }

    pub fn lock_all(&mut self) {
        self.unlocked.clear();
    }

    pub fn status(&mut self, store_key: &str) -> Vec<UnlockedEnvStatus> {
        self.prune_expired();
        self.unlocked
            .get(store_key)
            .into_iter()
            .flat_map(|entries| entries.iter())
            .map(|(env, entry)| UnlockedEnvStatus {
                env: env.clone(),
                expires_at_unix_seconds: entry.expires_at.unix_timestamp(),
            })
            .collect()
    }

    pub fn get_env_for_run(
        &mut self,
        store_key: &str,
        env: &str,
        current_snapshot: &StoreSnapshot,
    ) -> Result<BTreeMap<String, String>, CliError> {
        self.prune_expired();
        let Some(entry) = self
            .unlocked
            .get(store_key)
            .and_then(|entries| entries.get(env))
        else {
            return Err(CliError::EnvironmentNotUnlocked(env.to_string()));
        };

        if &entry.store_snapshot != current_snapshot {
            if let Some(entries) = self.unlocked.get_mut(store_key) {
                entries.remove(env);
            }
            return Err(CliError::UnlockInvalidated(env.to_string()));
        }

        Ok(entry.vars.clone())
    }

    fn prune_expired(&mut self) {
        let now = OffsetDateTime::now_utc();
        self.unlocked.retain(|_, entries| {
            entries.retain(|_, entry| entry.expires_at > now);
            !entries.is_empty()
        });
    }
}

pub fn bind_listener(paths: &AgentPaths) -> Result<UnixListener, CliError> {
    paths.ensure_runtime_dir()?;
    if paths.socket_path.exists() {
        fs::remove_file(&paths.socket_path)?;
    }
    let listener = UnixListener::bind(&paths.socket_path)?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}

pub fn spawn_server(
    listener: UnixListener,
    state: Arc<Mutex<AgentState>>,
) -> Result<AgentHandle, CliError> {
    let shutdown = Arc::new(AtomicBool::new(false));
    let shutdown_for_thread = Arc::clone(&shutdown);

    thread::spawn(move || {
        while !shutdown_for_thread.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let _ = handle_connection(stream, &state);
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(25));
                }
                Err(_) => break,
            }
        }
    });

    Ok(AgentHandle { shutdown })
}

pub fn serve_forever(
    listener: UnixListener,
    state: Arc<Mutex<AgentState>>,
) -> Result<(), CliError> {
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                handle_connection(stream, &state)?;
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(25));
            }
            Err(error) => return Err(CliError::Io(error)),
        }
    }
}

pub fn send_request(socket_path: &Path, request: &AgentRequest) -> Result<AgentResponse, CliError> {
    let mut stream =
        UnixStream::connect(socket_path).map_err(|_| CliError::UnlockAgentConnectionFailed)?;
    let encoded = serde_json::to_vec(request)?;
    stream.write_all(&encoded)?;
    stream.write_all(b"\n")?;
    stream.flush()?;

    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    if line.trim().is_empty() {
        return Err(CliError::UnlockAgentUnavailable);
    }

    Ok(serde_json::from_str(line.trim_end())?)
}

fn handle_connection(stream: UnixStream, state: &Arc<Mutex<AgentState>>) -> Result<(), CliError> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    if line.trim().is_empty() {
        return Ok(());
    }

    let request: AgentRequest = serde_json::from_str(line.trim_end())?;
    let response = {
        let mut state = state
            .lock()
            .expect("agent state mutex should not be poisoned");
        match request {
            AgentRequest::Unlock {
                store_key,
                env,
                vars,
                ttl_seconds,
                store_snapshot,
            } => {
                state.unlock(store_key, env, vars, Some(ttl_seconds), store_snapshot);
                AgentResponse::Ok
            }
            AgentRequest::LockEnv { store_key, env } => {
                if state.lock_env(&store_key, &env) {
                    AgentResponse::Ok
                } else {
                    AgentResponse::Error {
                        message: CliError::EnvironmentNotUnlocked(env).to_string(),
                    }
                }
            }
            AgentRequest::LockAll => {
                state.lock_all();
                AgentResponse::Ok
            }
            AgentRequest::Status { store_key } => AgentResponse::Status {
                unlocked_envs: state.status(&store_key),
            },
            AgentRequest::GetEnvForRun {
                store_key,
                env,
                store_snapshot,
            } => match state.get_env_for_run(&store_key, &env, &store_snapshot) {
                Ok(vars) => AgentResponse::EnvVars { env, vars },
                Err(error) => AgentResponse::Error {
                    message: error.to_string(),
                },
            },
        }
    };

    let mut stream = reader.into_inner();
    let encoded = serde_json::to_vec(&response)?;
    stream.write_all(&encoded)?;
    stream.write_all(b"\n")?;
    stream.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        sync::{Arc, Mutex},
        thread,
        time::Duration,
    };

    use tempfile::tempdir;

    use super::{
        AgentPaths, AgentRequest, AgentResponse, AgentState, StoreSnapshot, bind_listener,
        send_request, spawn_server,
    };

    fn snapshot(seed: i64) -> StoreSnapshot {
        StoreSnapshot {
            len: seed as u64,
            modified_unix_seconds: seed,
            modified_subsec_nanos: 0,
        }
    }

    #[test]
    fn state_returns_unlocked_env_when_snapshot_matches() {
        let mut state = AgentState::default();
        let mut vars = BTreeMap::new();
        vars.insert("TOKEN".to_string(), "secret".to_string());
        let store_snapshot = snapshot(1);

        state.unlock(
            "store-a".to_string(),
            "work".to_string(),
            vars.clone(),
            Some(60),
            store_snapshot.clone(),
        );
        let resolved = state
            .get_env_for_run("store-a", "work", &store_snapshot)
            .unwrap();

        assert_eq!(resolved, vars);
    }

    #[test]
    fn state_invalidates_unlock_when_store_changes() {
        let mut state = AgentState::default();
        state.unlock(
            "store-a".to_string(),
            "work".to_string(),
            BTreeMap::from([(String::from("TOKEN"), String::from("secret"))]),
            Some(60),
            snapshot(1),
        );

        let error = state
            .get_env_for_run("store-a", "work", &snapshot(2))
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "unlock invalidated for environment 'work' because the store changed"
        );
    }

    #[test]
    fn state_expires_unlocks() {
        let mut state = AgentState::default();
        state.unlock(
            "store-a".to_string(),
            "work".to_string(),
            BTreeMap::from([(String::from("TOKEN"), String::from("secret"))]),
            Some(0),
            snapshot(1),
        );
        thread::sleep(Duration::from_millis(5));

        let error = state
            .get_env_for_run("store-a", "work", &snapshot(1))
            .unwrap_err();
        assert_eq!(error.to_string(), "environment 'work' is not unlocked");
    }

    #[test]
    fn state_is_scoped_by_store_key() {
        let mut state = AgentState::default();
        state.unlock(
            "store-a".to_string(),
            "work".to_string(),
            BTreeMap::from([(String::from("TOKEN"), String::from("secret"))]),
            Some(60),
            snapshot(1),
        );

        let error = state
            .get_env_for_run("store-b", "work", &snapshot(1))
            .unwrap_err();
        assert_eq!(error.to_string(), "environment 'work' is not unlocked");
    }

    #[test]
    fn socket_roundtrip_handles_unlock_and_status() {
        let temp = tempdir().unwrap();
        let paths = AgentPaths {
            runtime_dir: temp.path().join("runtime"),
            socket_path: temp.path().join("runtime/agent.sock"),
        };
        let listener = bind_listener(&paths).unwrap();
        let state = Arc::new(Mutex::new(AgentState::default()));
        let handle = spawn_server(listener, Arc::clone(&state)).unwrap();

        let unlock = AgentRequest::Unlock {
            store_key: "store-a".to_string(),
            env: "work".to_string(),
            vars: BTreeMap::from([(String::from("TOKEN"), String::from("secret"))]),
            ttl_seconds: 60,
            store_snapshot: snapshot(1),
        };
        let response = send_request(&paths.socket_path, &unlock).unwrap();
        assert_eq!(response, AgentResponse::Ok);

        let response = send_request(
            &paths.socket_path,
            &AgentRequest::Status {
                store_key: "store-a".to_string(),
            },
        )
        .unwrap();
        match response {
            AgentResponse::Status { unlocked_envs } => {
                assert_eq!(unlocked_envs.len(), 1);
                assert_eq!(unlocked_envs[0].env, "work");
            }
            other => panic!("expected status response, got {other:?}"),
        }

        handle.shutdown();
    }
}
