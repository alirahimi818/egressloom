//! Keep wrappers and their ordinary descendants in one disposable process group.
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};

pub(super) fn spawn(command: &mut Command) -> std::io::Result<Child> {
    command.process_group(0).spawn()
}

pub(super) fn terminate(child: &mut Child) {
    // Only called before reaping the leader, so its PID cannot be reused.
    // SAFETY: spawn created this private group; killpg takes only scalar arguments.
    let group = child.id() as libc::pid_t;
    if group > 1 {
        unsafe { libc::killpg(group, libc::SIGKILL) };
    }
    let _ = child.kill();
    let _ = child.wait();
}
