use super::*;

fn write(text: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, text).unwrap();
    (dir, path)
}

#[test]
fn config_loads() {
    let (_dir, path) = write("api_id = 12345\napi_hash = \"abc\"\n");
    let config = Config::load(&path).unwrap();
    assert_eq!((config.api_id, config.api_hash.as_str()), (12345, "abc"));
}

#[test]
fn config_rejects_placeholder() {
    let (_dir, path) = write("api_id = 0\napi_hash = \"\"\n");
    let error = format!("{:#}", Config::load(&path).err().unwrap());
    assert!(error.contains("my.telegram.org"), "{error}");
}

#[test]
fn config_missing_file_explains() {
    let path = PathBuf::from("/nonexistent/tg-mcp/config.toml");
    let error = format!("{:#}", Config::load(&path).err().unwrap());
    assert!(error.contains("/nonexistent/tg-mcp/config.toml"), "{error}");
    assert!(error.contains("my.telegram.org"), "{error}");
}

#[test]
fn syntax_error_does_not_leak_hash() {
    let (_dir, path) = write("api_id = 1\napi_hash = \"SECRET\n");
    let error = format!("{:#}", Config::load(&path).err().unwrap());
    assert!(!error.contains("SECRET"), "{error}");
}
