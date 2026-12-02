use jbhttp::{EnvStore, ExecutionOptions, ExecutionSession};
use std::path::PathBuf;
use tokio::sync::Mutex;

pub struct DesktopState {
    pub workspace_root: PathBuf,
    pub session: ExecutionSession,
}

impl DesktopState {
    pub fn for_workspace(root: PathBuf) -> Self {
        let env_store = EnvStore::load(&root, None, None).unwrap_or_default();
        let default_env = env_store.env_names().into_iter().next();
        let options = ExecutionOptions {
            env_name: default_env,
            project_root: root.clone(),
            ..ExecutionOptions::default()
        };
        let session = ExecutionSession::new(options, env_store);
        Self {
            workspace_root: root,
            session,
        }
    }

    pub fn reload_env(&mut self) {
        let prev_env = self.session.options.env_name.clone();
        if let Ok(store) = EnvStore::load(&self.workspace_root, None, None) {
            let names = store.env_names();
            let next_env = prev_env
                .filter(|n| names.contains(n))
                .or_else(|| names.into_iter().next());
            self.session.env_store = store;
            self.session.options.env_name = next_env;
        }
    }
}

pub struct ManagedState(pub Mutex<DesktopState>);

impl ManagedState {
    pub fn new(initial_root: PathBuf) -> Self {
        Self(Mutex::new(DesktopState::for_workspace(initial_root)))
    }
}
