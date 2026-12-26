//! Noctalia pixel-stream v1 producer: one client, one shared RGBA8 buffer.

use std::ffi::c_void;
use std::io::{self, Read, Write};
use std::mem::{MaybeUninit, offset_of, size_of};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use pixel_weather::{
    DISPLAY_BYTES, DISPLAY_HEIGHT, DISPLAY_WIDTH, Hud, LOOP_SECONDS, PanelTheme, Scene, Season,
};

use crate::met::{Update, Weather, unix_now};
use crate::options::Options;

const HELLO: [u8; 8] = [1, 0, 0, 0, 1, 0, 0, 0];
const REQUEST: [u8; 8] = [2, 0, 0, 0, 0, 0, 0, 0];
const FRAME: [u8; 8] = [2, 0, 0, 0, 0, 0, 0, 0];
const TIMEOUT: Duration = Duration::from_secs(5);
const PERIOD: Duration = Duration::from_nanos(83_333_334); // at most 12 fps

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn handle_stop(_sig: libc::c_int) {
    STOP.store(true, Ordering::Relaxed);
}

fn install_signal_handlers() {
    STOP.store(false, Ordering::Relaxed);
    // SAFETY: sigaction with an async-signal-safe handler and empty mask.
    // Leaving sa_flags = 0 (no SA_RESTART) lets blocking syscalls return EINTR
    // so Drop runs and removes socket, status, and selection files cleanly.
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = handle_stop as *const () as libc::sighandler_t;
        libc::sigemptyset(&raw mut action.sa_mask);
        action.sa_flags = 0;
        let _ = libc::sigaction(libc::SIGTERM, &raw const action, ptr::null_mut());
        let _ = libc::sigaction(libc::SIGINT, &raw const action, ptr::null_mut());
    }
}

fn stopping() -> bool {
    STOP.load(Ordering::Relaxed)
}

fn sleep_interruptible(duration: Duration) {
    let req = libc::timespec {
        tv_sec: duration.as_secs() as libc::time_t,
        tv_nsec: duration.subsec_nanos() as libc::c_long,
    };
    // SAFETY: req is a valid initialized timespec; null rem is permitted by POSIX.
    unsafe {
        let _ = libc::nanosleep(&raw const req, ptr::null_mut());
    }
}

fn accept_one(server: &UnixListener) -> io::Result<Option<UnixStream>> {
    loop {
        if stopping() {
            return Ok(None);
        }
        // SAFETY: server owns a live listening fd; null peer pointers are valid.
        let fd = unsafe {
            libc::accept4(
                server.as_raw_fd(),
                ptr::null_mut(),
                ptr::null_mut(),
                libc::SOCK_CLOEXEC,
            )
        };
        if fd >= 0 {
            // SAFETY: accept4 returned a fresh owned file descriptor.
            return Ok(Some(unsafe { UnixStream::from_raw_fd(fd) }));
        }
        let err = io::Error::last_os_error();
        if err.kind() == io::ErrorKind::Interrupted {
            continue;
        }
        return Err(err);
    }
}

fn check(result: libc::c_int) -> io::Result<libc::c_int> {
    if result == -1 {
        Err(io::Error::last_os_error())
    } else {
        Ok(result)
    }
}

struct BoundPath<'a>(&'a Path);

impl Drop for BoundPath<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.0);
    }
}

pub fn serve(
    path: &Path,
    scene_id: &'static str,
    scene: Box<dyn Scene + Send>,
    options: Options,
) -> io::Result<()> {
    install_signal_handlers();
    let name = path.as_os_str().as_bytes();
    // SAFETY: sockaddr_un is a plain C struct; zero fills its path with NULs.
    let mut addr: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    if name.is_empty() || name.contains(&0) || name.len() >= addr.sun_path.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid Unix socket path",
        ));
    }
    addr.sun_family = libc::AF_UNIX as libc::sa_family_t;
    for (dst, &src) in addr.sun_path.iter_mut().zip(name) {
        *dst = src as libc::c_char;
    }
    let len = (offset_of!(libc::sockaddr_un, sun_path) + name.len() + 1) as libc::socklen_t;

    // SAFETY: socket returns a new owned fd; bind reads the initialized address.
    let server = unsafe {
        let fd = check(libc::socket(
            libc::AF_UNIX,
            libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC,
            0,
        ))?;
        let server = UnixListener::from_raw_fd(fd);
        check(libc::bind(fd, (&raw const addr).cast(), len))?;
        server
    };
    let _bound = BoundPath(path); // Only unlink a path we successfully bound.
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    let timeout = libc::timeval {
        tv_sec: TIMEOUT.as_secs() as _,
        tv_usec: 0,
    };
    // SAFETY: server owns a live fd and timeout has the specified length.
    unsafe {
        check(libc::setsockopt(
            server.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_RCVTIMEO,
            (&raw const timeout).cast(),
            size_of::<libc::timeval>() as libc::socklen_t,
        ))?;
        check(libc::listen(server.as_raw_fd(), 1))?;
    }
    let status = options.status.then(|| StatusFile::new(path));
    let result = match accept_one(&server) {
        Ok(Some(client)) => stream(client, scene_id, scene, options, status),
        Ok(None) => Ok(()),
        Err(err) => Err(err),
    };
    match result {
        Err(err)
            if matches!(
                err.kind(),
                io::ErrorKind::WouldBlock
                    | io::ErrorKind::TimedOut
                    | io::ErrorKind::BrokenPipe
                    | io::ErrorKind::ConnectionReset
            ) || (err.kind() == io::ErrorKind::Interrupted && stopping()) =>
        {
            Ok(())
        }
        other => other,
    }
}

struct Mapping(NonNull<u8>);

impl Mapping {
    fn new() -> io::Result<(Self, OwnedFd)> {
        // SAFETY: C string is terminated, fd is owned, mmap lends DISPLAY_BYTES
        // of writable memory and the shrink/grow seals keep that size fixed.
        unsafe {
            let fd = OwnedFd::from_raw_fd(check(libc::memfd_create(
                c"pixel-weather".as_ptr(),
                libc::MFD_CLOEXEC | libc::MFD_ALLOW_SEALING,
            ))?);
            let raw = fd.as_raw_fd();
            check(libc::ftruncate(raw, DISPLAY_BYTES as libc::off_t))?;
            check(libc::fcntl(
                raw,
                libc::F_ADD_SEALS,
                libc::F_SEAL_SHRINK | libc::F_SEAL_GROW | libc::F_SEAL_SEAL,
            ))?;
            let ptr = libc::mmap(
                ptr::null_mut(),
                DISPLAY_BYTES,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                raw,
                0,
            );
            if ptr == libc::MAP_FAILED {
                return Err(io::Error::last_os_error());
            }
            let Some(ptr) = NonNull::new(ptr.cast()) else {
                libc::munmap(ptr, DISPLAY_BYTES);
                return Err(io::Error::other("mmap returned a null address"));
            };
            Ok((Self(ptr), fd))
        }
    }

    fn pixels(&mut self) -> &mut [u8] {
        // SAFETY: mapping is live and this slice may not outlive its exclusive
        // borrow. REQUEST grants the producer access until FRAME is sent.
        unsafe { std::slice::from_raw_parts_mut(self.0.as_ptr(), DISPLAY_BYTES) }
    }
}

impl Drop for Mapping {
    fn drop(&mut self) {
        // SAFETY: this is the address and size obtained in new().
        unsafe { libc::munmap(self.0.as_ptr().cast(), DISPLAY_BYTES) };
    }
}

fn recv_is(client: &mut UnixStream, expected: &[u8; 8]) -> io::Result<bool> {
    // One read per packet. The extra byte lets us reject oversized packets.
    let mut buf = [0; 9];
    loop {
        if stopping() {
            return Ok(false);
        }
        match client.read(&mut buf) {
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Ok(n) => return Ok(&buf[..n] == expected),
            Err(err) => return Err(err),
        }
    }
}

fn send_packet(client: &UnixStream, bytes: &[u8], fd: Option<RawFd>) -> io::Result<()> {
    let mut iov = libc::iovec {
        iov_base: bytes.as_ptr() as *mut c_void,
        iov_len: bytes.len(),
    };
    // SAFETY: msghdr is a plain C struct, with unused pointer fields set to null.
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    let mut control = [0usize; 4]; // Aligned storage for one Linux SCM_RIGHTS fd.
    if let Some(fd) = fd {
        let width = size_of::<RawFd>() as libc::c_uint;
        // SAFETY: the CMSG sizes are calculated for one fd and the aligned
        // buffer remains live until sendmsg completes.
        unsafe {
            let space = libc::CMSG_SPACE(width);
            assert!(space as usize <= size_of::<[usize; 4]>());
            msg.msg_controllen = space as _;
            msg.msg_control = control.as_mut_ptr().cast();
            let hdr = libc::CMSG_FIRSTHDR(&msg);
            assert!(!hdr.is_null());
            (*hdr).cmsg_len = libc::CMSG_LEN(width) as _;
            (*hdr).cmsg_level = libc::SOL_SOCKET;
            (*hdr).cmsg_type = libc::SCM_RIGHTS;
            libc::CMSG_DATA(hdr).cast::<RawFd>().write_unaligned(fd);
        }
    }
    loop {
        // SAFETY: msg refers to the live iovec and, if present, control buffer.
        let n = unsafe { libc::sendmsg(client.as_raw_fd(), &msg, libc::MSG_NOSIGNAL) };
        if n == -1 {
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::Interrupted && !stopping() {
                continue;
            }
            return Err(err);
        }
        return if n as usize == bytes.len() {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::WriteZero,
                "short packet write",
            ))
        };
    }
}

struct StatusFile {
    path: PathBuf,
    selection: PathBuf,
    last: Option<(Update, Option<i64>, PanelTheme)>,
}

impl StatusFile {
    fn new(socket: &Path) -> Self {
        let mut name = socket.as_os_str().to_owned();
        name.push(".json");
        let mut selection = socket.as_os_str().to_owned();
        selection.push(".hour");
        Self {
            path: name.into(),
            selection: selection.into(),
            last: None,
        }
    }

    fn read_selection_once(&self) -> Option<Result<Option<i64>, ()>> {
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
            .open(&self.selection)
            .ok()?;
        let meta = file.metadata().ok()?;
        if !meta.is_file() {
            return Some(Ok(None));
        }
        let mut buf = [0u8; 41];
        let mut total = 0;
        loop {
            match file.read(&mut buf[total..]) {
                Ok(0) => break,
                Ok(n) => {
                    total += n;
                    if total == buf.len() {
                        return Some(Ok(None));
                    }
                }
                Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => return Some(Err(())),
            }
        }
        let text = match std::str::from_utf8(&buf[..total]) {
            Ok(s) => s.trim(),
            Err(_) => return Some(Err(())),
        };
        if text.is_empty() {
            return Some(Err(()));
        }
        if text.eq_ignore_ascii_case("now") {
            return Some(Ok(None));
        }
        match text.parse::<i64>() {
            Ok(ts) => Some(Ok(Some(ts))),
            Err(_) => Some(Err(())),
        }
    }

    fn selected(&self) -> Option<i64> {
        match self.read_selection_once()? {
            Ok(value) => value,
            Err(()) => {
                // Retry once in case the client truncated and is mid-write.
                sleep_interruptible(Duration::from_millis(1));
                self.read_selection_once()?.ok().flatten()
            }
        }
    }

    fn publish(
        &mut self,
        weather: &Weather,
        scene_id: &'static str,
        selection: Option<i64>,
        theme: PanelTheme,
    ) -> io::Result<()> {
        let update = weather.snapshot();
        if self
            .last
            .as_ref()
            .is_some_and(|(last, selected, old_theme)| {
                last == update && *selected == selection && *old_theme == theme
            })
        {
            return Ok(());
        }
        let mut tmp = self.path.as_os_str().to_owned();
        tmp.push(format!(".tmp.{}", std::process::id()));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        let result = (|| {
            let bytes = serde_json::to_vec(&weather.status(scene_id, selection, theme))?;
            file.write_all(&bytes)?;
            std::fs::rename(&tmp, &self.path)
        })();
        if let Err(err) = result {
            let _ = std::fs::remove_file(&tmp);
            return Err(err);
        }
        self.last = Some((update.clone(), selection, theme));
        Ok(())
    }
}

impl Drop for StatusFile {
    fn drop(&mut self) {
        if self.last.is_some() {
            let _ = std::fs::remove_file(&self.path);
        }
        let _ = std::fs::remove_file(&self.selection);
    }
}

fn local_season(unix_seconds: i64) -> Season {
    let Some(stamp) = libc::time_t::try_from(unix_seconds).ok() else {
        return Season::Plain;
    };
    let mut date = MaybeUninit::<libc::tm>::uninit();
    // SAFETY: stamp and date are valid input and output pointers; a non-null
    // result means libc initialized the local calendar date in our storage.
    unsafe {
        if libc::localtime_r(&raw const stamp, date.as_mut_ptr()).is_null() {
            return Season::Plain;
        }
        let date = date.assume_init();
        Season::for_date((date.tm_mon + 1) as u32, date.tm_mday as u32)
    }
}

fn stream(
    mut client: UnixStream,
    scene_id: &'static str,
    mut scene: Box<dyn Scene + Send>,
    mut options: Options,
    mut status: Option<StatusFile>,
) -> io::Result<()> {
    client.set_read_timeout(Some(TIMEOUT))?;
    client.set_write_timeout(Some(TIMEOUT))?;
    if !recv_is(&mut client, &HELLO)? {
        return Ok(());
    }
    let (mut mapping, fd) = Mapping::new()?;
    let mut setup = [0; 16];
    for (dst, value) in setup.as_chunks_mut::<4>().0.iter_mut().zip([
        1u32,
        0,
        DISPLAY_WIDTH as u32,
        DISPLAY_HEIGHT as u32,
    ]) {
        dst.copy_from_slice(&value.to_le_bytes());
    }
    send_packet(&client, &setup, Some(fd.as_raw_fd()))?;
    drop(fd); // Both mappings remain valid after closing the producer's fd.
    if !recv_is(&mut client, &REQUEST)? {
        return Ok(());
    }
    let place_label = options.place_label.take();
    let hud_locale = options.hud_locale;
    let temp_unit = options.temp_unit;
    let mut weather = Weather::start(options)?;
    let mut panel_theme = scene.panel_theme();
    let start = Instant::now();
    let mut deadline = start;
    let mut next_weather_check = start;
    let mut next_sky_update = start;
    let mut last_look = None;
    let mut last_reading = None;
    let mut last_request = None;
    let poll_period = if status.is_some() {
        Duration::from_millis(250)
    } else {
        Duration::from_secs(1)
    };
    loop {
        if stopping() {
            return Ok(());
        }
        let wait = deadline.saturating_duration_since(Instant::now());
        if !wait.is_zero() {
            sleep_interruptible(wait);
            if stopping() {
                return Ok(());
            }
        }
        let now = Instant::now();
        deadline = now + PERIOD;
        // A click can be serviced by the very next requested frame, independent
        // of the slower forecast poll. Between frame requests the producer sleeps.
        let requested = status.as_ref().and_then(StatusFile::selected);
        if requested != last_request || now >= next_weather_check {
            last_request = requested;
            let (sky, conditions, ground, selected) = weather.current(requested);
            scene.set_season(local_season(selected.unwrap_or_else(unix_now)));
            let mut hud_changed = false;
            if let Some(label) = &place_label {
                let reading = weather.reading(selected);
                if last_reading != Some(reading) {
                    scene.set_hud(Hud::with_options(label, reading, hud_locale, temp_unit));
                    last_reading = Some(reading);
                    hud_changed = true;
                }
            }
            if let Some(sky) = sky {
                let look = Some((conditions, selected, ground.coverage()));
                if hud_changed || now >= next_sky_update || last_look != look {
                    scene.set_weather_with_ground(sky, conditions, ground);
                    panel_theme = scene.panel_theme();
                    next_sky_update = now + Duration::from_secs(60);
                    last_look = look;
                }
            }
            if let Some(status) = &mut status {
                status.publish(&weather, scene_id, selected, panel_theme)?;
            }
            next_weather_check = now + poll_period;
        }
        let phase = std::f64::consts::TAU
            * (now.duration_since(start).as_secs_f64() % LOOP_SECONDS)
            / LOOP_SECONDS;
        scene.draw(phase);
        scene.write_rgba_2x(mapping.pixels());
        send_packet(&client, &FRAME, None)?;
        if !recv_is(&mut client, &REQUEST)? {
            return Ok(());
        }
    }
}
