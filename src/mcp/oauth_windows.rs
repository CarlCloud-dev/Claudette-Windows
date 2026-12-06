use std::path::Path;

use super::{Source, config::Scope};
use crate::json::Object;

pub(super) fn supports(_config: &Object) -> bool { false }

pub(super) fn client_id(_config: &Object) -> Option<&str> { None }

pub(super) struct Store;

impl Store {
    pub(super) fn new(_name: &str, _config: &Object, _cwd: &Path, _source: &Source) -> Option<Self> { None }
    pub(super) fn for_scope(_name: &str, _config: &Object, _cwd: &Path, _scope: Scope) -> Option<Self> { None }
    pub(super) fn clear(&self) -> anyhow::Result<()> { Ok(()) }
    pub(super) fn set_client_secret(&self, _secret: String) -> anyhow::Result<()> {
        anyhow::bail!("Local MCP OAuth is unavailable in this Windows build")
    }
    pub(super) async fn access_token(&self) -> anyhow::Result<Option<String>> { Ok(None) }
    pub(super) async fn refresh_rejected(&self, _rejected: Option<&str>) -> anyhow::Result<bool> { Ok(false) }
    pub(super) async fn login(&self, _config: &Object, _headers: &[(String, String)], _no_browser: bool) -> anyhow::Result<()> {
        anyhow::bail!("Local MCP OAuth is unavailable in this Windows build")
    }
}
