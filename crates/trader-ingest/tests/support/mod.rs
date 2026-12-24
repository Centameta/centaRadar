use std::{
    fmt::Write,
    process::{ChildStdin, Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

pub fn unix_now_ns() -> i64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock before Unix epoch")
        .as_nanos();
    i64::try_from(nanos).expect("clock out of range")
}

pub fn psql(args: &[&str], write_input: impl FnOnce(&mut ChildStdin)) -> String {
    let mut child = Command::new("psql")
        .args(["-XAtq", "-w", "-v", "ON_ERROR_STOP=1", "-f", "-"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("start psql");
    let mut input = child.stdin.take().expect("open psql input");
    write_input(&mut input);
    drop(input);
    let output = child.wait_with_output().expect("wait for psql");
    assert!(
        output.status.success(),
        "psql exited with {}",
        output.status
    );
    String::from_utf8(output.stdout).expect("decode psql assertion result")
}

pub fn hex_copy_field(bytes: &[u8]) -> String {
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut hex, "{byte:02x}").expect("encode COPY field");
    }
    hex
}
