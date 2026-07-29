use anyhow::Context;
use std::ffi::OsString;
use std::io::Write;
use std::process::{Command, Stdio};

pub fn format_rust(source: &[u8]) -> anyhow::Result<Vec<u8>> {
    let executable = std::env::var_os("RUSTFMT").unwrap_or_else(|| OsString::from("rustfmt"));
    let mut child = Command::new(&executable)
        .args(["--emit", "stdout", "--edition", "2024"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("start rustfmt executable {}", executable.to_string_lossy()))?;

    child
        .stdin
        .take()
        .context("open rustfmt standard input")?
        .write_all(source)
        .context("send generated Rust to rustfmt")?;

    let output = child
        .wait_with_output()
        .context("wait for rustfmt to format generated Rust")?;
    if !output.status.success() {
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!(
            "rustfmt rejected generated Rust with status {}: {}",
            output.status,
            diagnostic.trim()
        );
    }
    if output.stdout.is_empty() && !source.is_empty() {
        anyhow::bail!("rustfmt succeeded without returning formatted Rust");
    }
    Ok(output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rustfmt_formats_generated_source_from_standard_input() {
        let formatted =
            format_rust(b"pub struct Example { pub first: u32, pub second: u64 }\n").unwrap();

        assert_eq!(
            String::from_utf8(formatted).unwrap(),
            "pub struct Example {\n    pub first: u32,\n    pub second: u64,\n}\n"
        );
    }

    #[test]
    fn invalid_generated_rust_reports_rustfmt_failure() {
        let error = format_rust(b"pub fn definitely_not_valid( {\n")
            .unwrap_err()
            .to_string();

        assert!(error.contains("rustfmt rejected generated Rust"));
    }
}
