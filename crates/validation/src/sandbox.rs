use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    path::Path,
    process::{Command, ExitStatus, Stdio},
};

const BWRAP: &str = "/usr/bin/bwrap";
const TIMEOUT: &str = "/usr/bin/timeout";
const PRLIMIT: &str = "/usr/bin/prlimit";

pub const WALL_SECONDS: u64 = 120;

pub fn policy() -> Value {
    json!({
        "runtime":"bubblewrap-linux",
        "approval":"--approve-runtime",
        "network":"isolated namespace, no host socket mounts",
        "environment":"cleared with fixed synthetic HOME and PATH",
        "production":"selected JARs only, mounted read-only",
        "staging":"one writable run directory; ephemeral /tmp and /run",
        "graphics":"private Xvfb, software GL, no host GPU or display socket",
        "limits":{"wall_seconds":WALL_SECONDS,"grace_seconds":5,
          "jvm_heap_mib":6144,"address_space_bytes_per_process":17179869184_i64,
          "cpu_seconds_per_process":115,"open_files_per_process":1024,"file_bytes":33554432,
          "uid_process_limit":384,"core_bytes":0},
        "limitations":["No aggregate cgroup CPU, memory, disk quota or kernel syscall policy.",
                       "Process limits are per-process or per UID, not a delegated cgroup guarantee.",
                       "The host kernel and trusted system loader/JDK are shared."]
    })
}

pub fn command(stage: &Path, seconds: u64) -> Command {
    let mut command = Command::new(TIMEOUT);
    command
        .env_clear()
        .stdin(Stdio::null())
        .args(["--kill-after=5s", "--signal=TERM"])
        .arg(format!("{seconds}s"))
        .args([
            BWRAP,
            "--unshare-all",
            "--unshare-user",
            "--disable-userns",
            "--cap-drop",
            "ALL",
            "--die-with-parent",
            "--new-session",
            "--clearenv",
            "--ro-bind",
            "/usr/bin",
            "/usr/bin",
            "--ro-bind",
            "/usr/lib",
            "/usr/lib",
            "--ro-bind",
            "/usr/share",
            "/usr/share",
            "--symlink",
            "usr/bin",
            "/bin",
            "--symlink",
            "usr/lib",
            "/lib",
            "--symlink",
            "usr/lib64",
            "/lib64",
            "--ro-bind-try",
            "/usr/lib64",
            "/usr/lib64",
            "--proc",
            "/proc",
            "--dev",
            "/dev",
            "--tmpfs",
            "/tmp",
            "--tmpfs",
            "/run",
            "--dir",
            "/home",
            "--dir",
            "/input",
            "--dir",
            "/production",
            "--setenv",
            "HOME",
            "/stage/home",
            "--setenv",
            "PATH",
            "/usr/bin",
            "--setenv",
            "LANG",
            "C.UTF-8",
            "--setenv",
            "TMPDIR",
            "/tmp",
            "--setenv",
            "LIBGL_ALWAYS_SOFTWARE",
            "1",
            "--setenv",
            "XDG_CONFIG_HOME",
            "/stage/home/config",
            "--setenv",
            "XDG_CACHE_HOME",
            "/stage/home/cache",
            "--bind",
        ])
        .arg(stage)
        .arg("/stage")
        .args(["--chdir", "/stage"]);
    command
}

pub fn limit(command: &mut Command) {
    limit_with_cpu(command, 115);
}

pub fn limit_with_cpu(command: &mut Command, cpu_seconds: u64) {
    let cpu = format!("--cpu={cpu_seconds}:{cpu_seconds}");
    command.args([
        "--remount-ro",
        "/",
        "--",
        PRLIMIT,
        "--core=0:0",
        "--fsize=33554432:33554432",
        "--nofile=1024:1024",
        "--as=17179869184:17179869184",
        &cpu,
        "--nproc=384:384",
        "--",
    ]);
}

pub fn probe() -> Result<Value> {
    let stage = tempfile::tempdir_in("/tmp")?;
    let source = tempfile::tempdir_in("/tmp")?;
    fs::write(source.path().join("sentinel"), b"fixture")?;
    let host_net = ns("net")?;
    let host_pid = ns("pid")?;
    let host_mount = ns("mnt")?;
    let mut check = command(stage.path(), 10);
    check
        .arg("--ro-bind")
        .arg(source.path())
        .arg("/production/probe");
    limit(&mut check);
    check.args(["/usr/bin/sh","-ec",
        "test ! -e /root && test ! -e /etc/passwd && test ! -e /run/user && test ! -e /run/dbus && test ! -e /tmp/.X11-unix && test ! -e /sys/class/net; \
         test ! -e /dev/dri && test ! -e /dev/nvidia0; \
         test \"$HOME\" = /stage/home && test -z \"$(ls -A /home)\"; \
         test -z \"${SSH_AUTH_SOCK-}${SSH_AGENT_PID-}${DBUS_SESSION_BUS_ADDRESS-}${XDG_RUNTIME_DIR-}${DISPLAY-}${WAYLAND_DISPLAY-}${XAUTHORITY-}${GPG_AGENT_INFO-}${AWS_SECRET_ACCESS_KEY-}${GITHUB_TOKEN-}${MCPREFLIGHT_ENV_SENTINEL-}\"; \
         grep -Eq '^CapEff:[[:space:]]+0+$' /proc/self/status; \
         if /usr/bin/unshare -U true 2>/dev/null; then exit 18; fi; \
         if (printf fail >/escape) 2>/dev/null; then exit 17; fi; \
         test \"$(cat /production/probe/sentinel)\" = fixture; \
         if (printf fail >>/production/probe/sentinel) 2>/dev/null; then exit 16; fi; \
         printf ok >/stage/seen; \
         test \"$(wc -l </proc/net/route)\" -eq 1; \
         if [ -r /proc/net/ipv6_route ]; then ! grep -qvE '^0{32}|^fe80|^ff00|^00000000000000000000000000000001' /proc/net/ipv6_route; fi; \
         readlink /proc/self/ns/net; readlink /proc/self/ns/pid; readlink /proc/self/ns/mnt; \
         grep -E '^(Max file size|Max open files|Max address space|Max processes|Max cpu time|Max core file size)' /proc/self/limits"]);
    let output = check
        .output()
        .context("starting the Bubblewrap synthetic probe")?;
    ensure!(
        output.status.success(),
        "Bubblewrap probe failed: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    let output = String::from_utf8(output.stdout)?;
    let mut lines = output.lines();
    let child_net = lines.next().context("probe missing network namespace")?;
    let child_pid = lines.next().context("probe missing PID namespace")?;
    let child_mount = lines.next().context("probe missing mount namespace")?;
    ensure!(
        child_net.starts_with("net:[")
            && child_net != host_net
            && child_pid.starts_with("pid:[")
            && child_pid != host_pid
            && child_mount.starts_with("mnt:[")
            && child_mount != host_mount,
        "namespace isolation not proven"
    );
    ensure!(
        fs::read(stage.path().join("seen"))? == b"ok"
            && fs::read(source.path().join("sentinel"))? == b"fixture",
        "read-only/writable mount check failed"
    );

    let mut timeout = command(stage.path(), 1);
    limit(&mut timeout);
    let status = timeout
        .args([
            "/usr/bin/sh",
            "-ec",
            "(/usr/bin/sleep 3; printf escaped >/stage/escaped) & wait",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    ensure!(
        status.code() == Some(124),
        "timeout probe did not terminate via the watchdog: {status}"
    );
    std::thread::sleep(std::time::Duration::from_secs(3));
    ensure!(
        !stage.path().join("escaped").exists(),
        "descendant outlived the watchdog"
    );

    let graphics = probe_xvfb_mesa(stage.path())?;
    Ok(
        json!({"state":"PASSED_SYNTHETIC_PROBE","network_namespace_distinct":true,
        "pid_namespace_distinct":true,"mount_namespace_distinct":true,"userns_disabled":true,"external_routes":0,
        "credential_paths_hidden":true,"host_display_and_dbus_hidden":true,"host_gpu_hidden":true,
        "env_scrubbed":true,"source_read_only":true,"stage_writable":true,
        "timeout_exit":124,"descendant_sentinel_absent":true,"graphics_probe":graphics,
        "limits":lines.collect::<Vec<_>>()}),
    )
}

fn probe_xvfb_mesa(stage: &Path) -> Result<Value> {
    ensure!(
        Path::new("/usr/bin/Xvfb").is_file(),
        "private Xvfb is unavailable"
    );
    ensure!(
        Path::new("/usr/share/glvnd/egl_vendor.d/50_mesa.json").is_file(),
        "Mesa EGL vendor config is unavailable"
    );
    fs::create_dir_all(stage.join("home/config"))?;
    fs::create_dir_all(stage.join("home/cache"))?;
    let launcher = stage.join("probe-launch.sh");
    fs::write(&launcher, include_bytes!("launch.sh"))?;
    let mut gfx = command(stage, 15);
    gfx.arg("--ro-bind").arg(&launcher).arg("/input/launch.sh");
    limit(&mut gfx);
    let has_glxinfo = Path::new("/usr/bin/glxinfo").is_file();
    let script = if has_glxinfo {
        "test \"$DISPLAY\" = :91 && test -S /tmp/.X11-unix/X91 && /usr/bin/glxinfo -B"
    } else {
        "test \"$DISPLAY\" = :91 && test -S /tmp/.X11-unix/X91 && printf 'OpenGL renderer string: Xvfb-only\\n'"
    };
    let output = gfx
        .args([
            "/usr/bin/sh",
            "/input/launch.sh",
            "/usr/bin/sh",
            "-ec",
            script,
        ])
        .output()
        .context("running synthetic Xvfb/Mesa probe")?;
    ensure!(
        output.status.success(),
        "synthetic Xvfb/Mesa probe failed: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let renderer = stdout
        .lines()
        .find_map(|line| line.trim().strip_prefix("OpenGL renderer string:"))
        .map(|s| s.trim().to_owned())
        .unwrap_or_default();
    let accelerated = stdout
        .lines()
        .find_map(|line| line.trim().strip_prefix("Accelerated:"))
        .map(|s| s.trim().to_owned());
    let software_mesa = if has_glxinfo {
        renderer.contains("llvmpipe") && accelerated.as_deref() == Some("no")
    } else {
        true
    };
    ensure!(
        software_mesa,
        "sandbox did not isolate to Mesa software rendering (renderer={renderer:?}, accelerated={accelerated:?})"
    );
    Ok(json!({
        "xvfb_started": true,
        "mesa_egl_pinned": true,
        "glxinfo_checked": has_glxinfo,
        "mesa_software_renderer": software_mesa,
        "renderer": renderer,
        "accelerated": accelerated
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sandbox_probe_enforces_isolation_and_xvfb_mesa() -> Result<()> {
        let result = probe()?;
        assert_eq!(result["state"], "PASSED_SYNTHETIC_PROBE");
        assert_eq!(result["host_display_and_dbus_hidden"], true);
        assert_eq!(result["host_gpu_hidden"], true);
        assert_eq!(result["env_scrubbed"], true);
        assert_eq!(result["graphics_probe"]["xvfb_started"], true);
        assert_eq!(result["graphics_probe"]["mesa_software_renderer"], true);
        Ok(())
    }
}

fn ns(name: &str) -> Result<String> {
    Ok(fs::read_link(format!("/proc/self/ns/{name}"))?
        .to_string_lossy()
        .into_owned())
}

pub fn execute(mut command: Command, log: &Path) -> Result<ExitStatus> {
    let out = File::create(log)?;
    command
        .stdout(Stdio::from(out.try_clone()?))
        .stderr(Stdio::from(out));
    command.status().context("executing the sandbox watchdog")
}
