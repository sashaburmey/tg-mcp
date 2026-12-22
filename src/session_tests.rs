use std::os::unix::fs::PermissionsExt as _;

use grammers_session::types::PeerAuth;

use super::*;

fn paths(dir: &Path) -> Paths {
    Paths {
        config: dir.join("config.toml"),
        session: dir.join("data/session.json"),
        peers: dir.join("cache/peers.json"),
        media_dir: dir.join("cache/media"),
    }
}

fn logged_in() -> MemorySession {
    let mut data = SessionData { home_dc: 2, ..Default::default() };
    data.dc_options.get_mut(&2).unwrap().auth_key = Some([7; 256]);
    MemorySession::from(data)
}

/// Paths with a config and a saved session, enough to build a connection without using it.
pub fn ready(dir: &Path) -> Paths {
    let paths = paths(dir);
    std::fs::write(&paths.config, "api_id = 1\napi_hash = \"x\"\n").unwrap();
    save_auth(&logged_in(), &paths.session).unwrap();
    paths
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn auth_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths(dir.path());
    save_auth(&logged_in(), &paths.session).unwrap();
    let loaded = load(&paths).unwrap();
    assert_eq!(loaded.home_dc_id().unwrap(), 2);
    assert_eq!(loaded.dc_option(2).unwrap().unwrap().auth_key, Some([7; 256]));
}

#[test]
fn auth_file_is_private() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths(dir.path());
    save_auth(&logged_in(), &paths.session).unwrap();
    assert_eq!(mode(&paths.session), 0o600);
    assert_eq!(mode(paths.session.parent().unwrap()), 0o700);

    std::fs::set_permissions(&paths.session, std::fs::Permissions::from_mode(0o644)).unwrap();
    save_auth(&logged_in(), &paths.session).unwrap();
    assert_eq!(mode(&paths.session), 0o600);
}

#[test]
fn missing_session_mentions_login() {
    let dir = tempfile::tempdir().unwrap();
    let error = format!("{:#}", load(&paths(dir.path())).err().unwrap());
    assert!(error.contains("tg-mcp login"), "{error}");
}

#[test]
fn peers_roundtrip_and_corrupt_peers_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths(dir.path());
    save_auth(&logged_in(), &paths.session).unwrap();
    let peer = PeerInfo::Channel { id: 42, auth: Some(PeerAuth::from_hash(99)), kind: None };
    save_peers(std::slice::from_ref(&peer), &paths.peers).unwrap();
    assert_eq!(load_peers(&paths.peers), vec![peer]);

    std::fs::write(&paths.peers, "{oops").unwrap();
    assert!(load_peers(&paths.peers).is_empty());
    assert!(load(&paths).is_ok());
}

#[test]
fn new_login_forgets_old_peers() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths(dir.path());
    save_peers(&[PeerInfo::Chat { id: 1 }], &paths.peers).unwrap();
    save_login(&logged_in(), &paths).unwrap();
    assert!(!paths.peers.exists());
    assert!(load(&paths).is_ok());
    save_login(&logged_in(), &paths).unwrap();
}
