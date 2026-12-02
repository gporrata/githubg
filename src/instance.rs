use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

use crate::store::config_directory;

#[cfg(unix)]
use std::os::unix::io::AsRawFd;

#[cfg(unix)]
const LOCK_EXCLUSIVE: i32 = 2;
#[cfg(unix)]
const LOCK_NONBLOCK: i32 = 4;

static INSTANCE_LOCK: OnceLock<File> = OnceLock::new();
static FOCUS_REQUESTED: AtomicBool = AtomicBool::new(false);

#[cfg(unix)]
extern "C" {
    fn flock(file_descriptor: i32, operation: i32) -> i32;
}

pub fn claim_instance() -> Result<bool, ()> {
    let directory = config_directory().ok_or(())?;
    fs::create_dir_all(&directory).map_err(|_| ())?;
    let lock_path = directory.join("instance.lock");
    let lock_file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .map_err(|_| ())?;
    if !lock_file_exclusively(&lock_file) {
        focus_existing(&directory);
        return Ok(false);
    }
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|_| ())?;
    let port = listener.local_addr().map_err(|_| ())?.port();
    let mut port_file = File::create(directory.join("instance.port")).map_err(|_| ())?;
    writeln!(port_file, "{port}").map_err(|_| ())?;
    thread::spawn(move || listen_for_focus(listener));
    let _ = INSTANCE_LOCK.set(lock_file);
    Ok(true)
}

pub fn take_focus_request() -> bool {
    FOCUS_REQUESTED.swap(false, Ordering::SeqCst)
}

#[cfg(unix)]
fn lock_file_exclusively(lock_file: &File) -> bool {
    unsafe { flock(lock_file.as_raw_fd(), LOCK_EXCLUSIVE | LOCK_NONBLOCK) == 0 }
}

#[cfg(not(unix))]
fn lock_file_exclusively(_lock_file: &File) -> bool {
    true
}

fn listen_for_focus(listener: TcpListener) {
    for stream in listener.incoming().flatten() {
        FOCUS_REQUESTED.store(true, Ordering::SeqCst);
        drop(stream);
    }
}

fn focus_existing(directory: &Path) {
    for _ in 0..20 {
        if let Some(port) = read_port(directory) {
            let address = std::net::SocketAddr::from((Ipv4Addr::LOCALHOST, port));
            if TcpStream::connect_timeout(&address, Duration::from_millis(200)).is_ok() {
                return;
            }
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn read_port(directory: &Path) -> Option<u16> {
    let text = fs::read_to_string(directory.join("instance.port")).ok()?;
    text.trim().parse().ok()
}
