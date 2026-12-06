// Host binding for use std::http. The generated program invokes curl directly.
fn http_get_text(url: String) -> String {
    use std::io::Read;
    use std::process::{Command, Stdio};

    const MAX_BYTES: usize = 4 * 1024 * 1024;
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        fail("http_get_text expected an http:// or https:// URL");
    }
    let mut child = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" })
        .args([
            "--disable", "--proto", "=http,https", "--proto-redir", "=http,https",
            "--location", "--max-redirs", "3", "--connect-timeout", "5", "--max-time", "15",
            "--fail", "--silent", "--show-error", "--globoff", "--",
        ])
        .arg(&url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap_or_else(|e| fail(&format!("http_get_text could not start curl: {e}")));
    let mut body = Vec::new();
    let read = child.stdout.take().unwrap().take(MAX_BYTES as u64 + 1).read_to_end(&mut body);
    if read.is_err() || body.len() > MAX_BYTES {
        let _ = child.kill();
        let _ = child.wait();
        if let Err(e) = read {
            fail(&format!("http_get_text could not read response: {e}"));
        }
        fail("http_get_text response exceeds 4 MiB");
    }
    let status = child.wait().unwrap_or_else(|e| fail(&format!("http_get_text: {e}")));
    if !status.success() {
        fail(&format!("http_get_text failed ({status})"));
    }
    String::from_utf8(body).unwrap_or_else(|_| fail("http_get_text response is not UTF-8"))
}
