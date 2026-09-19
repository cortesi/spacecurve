//! Integration test that exercises the web build task.
#![allow(clippy::result_large_err)]

#[path = "../src/cargo_env.rs"]
mod cargo_env;

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::cargo_env;

    // Ensure the web crate compiles for wasm via the xtask build flow.
    // This guards against API drift that breaks wasm builds while host tests
    // still pass.
    #[cfg(not(target_os = "windows"))]
    #[test]
    fn web_build_task_succeeds() {
        // Compute repo root from this crate's manifest dir.
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let repo_root = manifest_dir
            .parent()
            .and_then(|p| p.parent())
            .expect("expected crates/<name> structure")
            .to_path_buf();

        let output = cargo_env::command("cargo")
            .arg("run")
            .arg("--package")
            .arg("xtask")
            .arg("--")
            .arg("web")
            .arg("build")
            .current_dir(&repo_root)
            .output()
            .expect("failed to run xtask web build");

        if !output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            panic!(
                "web build failed. status: {}\nstdout:\n{}\nstderr:\n{}",
                output.status, stdout, stderr
            );
        }
    }
}
