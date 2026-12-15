use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClipboardPayload {
    pub format: u32,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ClipboardSnapshot {
    pub sequence: u64,
    pub formats: Vec<ClipboardPayload>,
}

pub trait ClipboardBackend {
    fn open(&mut self) -> Result<(), PlatformError>;
    fn close(&mut self) -> Result<(), PlatformError>;
    fn enumerate_formats(&mut self) -> Result<Vec<u32>, PlatformError>;
    fn read_format(&mut self, format: u32) -> Result<Vec<u8>, PlatformError>;
    fn write_formats(&mut self, formats: &[ClipboardPayload]) -> Result<(), PlatformError>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlatformErrorKind {
    Access,
    AlreadyRunning,
    InvalidInput,
    Timeout,
    Io,
    Unsupported,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlatformError {
    pub kind: PlatformErrorKind,
    pub message: String,
}

impl PlatformError {
    pub fn new(kind: PlatformErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for PlatformError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}: {}",
            match self.kind {
                PlatformErrorKind::Access => "access",
                PlatformErrorKind::AlreadyRunning => "already running",
                PlatformErrorKind::InvalidInput => "invalid input",
                PlatformErrorKind::Timeout => "timeout",
                PlatformErrorKind::Io => "I/O",
                PlatformErrorKind::Unsupported => "unsupported",
            },
            self.message
        )
    }
}

impl std::error::Error for PlatformError {}

pub fn capture_clipboard<B: ClipboardBackend>(
    backend: &mut B,
    sequence: u64,
) -> Result<ClipboardSnapshot, PlatformError> {
    backend.open()?;
    let formats = backend.enumerate_formats()?;
    let mut payloads = Vec::with_capacity(formats.len());
    for format in formats {
        payloads.push(ClipboardPayload {
            format,
            bytes: backend.read_format(format)?,
        });
    }
    backend.close()?;
    Ok(ClipboardSnapshot {
        sequence,
        formats: payloads,
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PasteModifier {
    Shift,
    Control,
    Alt,
    Win,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeyAction {
    pub key: u16,
    pub modifiers: Vec<PasteModifier>,
    pub repeat: u32,
}

pub fn parse_send_keys(input: &str) -> Result<Vec<KeyAction>, PlatformError> {
    let mut actions = Vec::new();
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '+' => actions.push(KeyAction {
                key: 0x10,
                modifiers: vec![PasteModifier::Shift],
                repeat: 1,
            }),
            '^' => actions.push(KeyAction {
                key: 0x11,
                modifiers: vec![PasteModifier::Control],
                repeat: 1,
            }),
            '%' => actions.push(KeyAction {
                key: 0x12,
                modifiers: vec![PasteModifier::Alt],
                repeat: 1,
            }),
            '{' => {
                let mut name = String::new();
                for next in chars.by_ref() {
                    if next == '}' {
                        break;
                    }
                    name.push(next);
                }
                if name.is_empty() {
                    return Err(PlatformError::new(
                        PlatformErrorKind::InvalidInput,
                        "empty SendKeys name",
                    ));
                }
                let mut parts = name.split_whitespace();
                let key_name = parts.next().unwrap_or_default();
                let repeat = match parts.next() {
                    None => 1,
                    Some(value) => value.parse::<u32>().map_err(|_| {
                        PlatformError::new(
                            PlatformErrorKind::InvalidInput,
                            format!("invalid SendKeys repeat: {value}"),
                        )
                    })?,
                };
                let key = send_key_virtual_key(key_name).ok_or_else(|| {
                    PlatformError::new(
                        PlatformErrorKind::InvalidInput,
                        format!("unknown SendKeys key: {key_name}"),
                    )
                })?;
                actions.push(KeyAction {
                    key,
                    modifiers: Vec::new(),
                    repeat,
                });
            }
            '~' => actions.push(KeyAction {
                key: 0x0D,
                modifiers: Vec::new(),
                repeat: 1,
            }),
            ' ' | '\n' | '\r' => actions.push(KeyAction {
                key: ch as u16,
                modifiers: Vec::new(),
                repeat: 1,
            }),
            _ => actions.push(KeyAction {
                key: ch as u16,
                modifiers: Vec::new(),
                repeat: 1,
            }),
        }
        let _ = chars.peek();
    }
    Ok(actions)
}

fn send_key_virtual_key(name: &str) -> Option<u16> {
    let name = name.to_ascii_uppercase();
    match name.as_str() {
        "ENTER" => Some(0x0D),
        "ESC" | "ESCAPE" => Some(0x1B),
        "TAB" => Some(0x09),
        "BACKSPACE" | "BS" | "BKSP" => Some(0x08),
        "DELETE" | "DEL" => Some(0x2E),
        "INSERT" | "INS" => Some(0x2D),
        "LEFT" => Some(0x25),
        "UP" => Some(0x26),
        "RIGHT" => Some(0x27),
        "DOWN" => Some(0x28),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "PGUP" => Some(0x21),
        "PGDN" => Some(0x22),
        "CAPSLOCK" => Some(0x14),
        "NUMLOCK" => Some(0x90),
        "SCROLLLOCK" => Some(0x91),
        "LWIN" | "WIN" => Some(0x5B),
        "RWIN" => Some(0x5C),
        "CONTROL" | "CTRL" => Some(0x11),
        "SHIFT" => Some(0x10),
        "ALT" => Some(0x12),
        name if name.len() == 2 && name.starts_with('F') => name[1..]
            .parse::<u16>()
            .ok()
            .and_then(|number| (1..=24).contains(&number).then_some(0x70 + number - 1)),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HotKey {
    pub virtual_key: u16,
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub win: bool,
}

impl HotKey {
    pub fn modifier_flags(&self) -> u32 {
        let mut flags = 0;
        if self.shift {
            flags |= 0x0004;
        }
        if self.control {
            flags |= 0x0002;
        }
        if self.alt {
            flags |= 0x0001;
        }
        if self.win {
            flags |= 0x0008;
        }
        flags
    }
}

pub fn hotkey_from_packed(value: u32) -> HotKey {
    HotKey {
        virtual_key: (value & 0xffff) as u16,
        shift: value & 0x010000 != 0,
        control: value & 0x020000 != 0,
        alt: value & 0x040000 != 0,
        win: value & 0x080000 != 0,
    }
}

pub fn hotkey_to_packed(key: HotKey) -> u32 {
    key.virtual_key as u32
        | if key.shift { 0x010000 } else { 0 }
        | if key.control { 0x020000 } else { 0 }
        | if key.alt { 0x040000 } else { 0 }
        | if key.win { 0x080000 } else { 0 }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrayEvent {
    Added,
    Removed,
    LeftClick,
    RightClick,
    BalloonDismissed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrayIconState {
    pub enabled: bool,
    pub hidden: bool,
    pub tooltip: String,
}

impl TrayIconState {
    pub fn legacy_tooltip_length(&self) -> String {
        let mut chars = self.tooltip.chars().take(127).collect::<String>();
        if chars.len() > 127 {
            chars.truncate(127);
        }
        chars
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PowerEvent {
    Suspend,
    ResumeAutomatic,
    Resume,
    BatteryLow,
}

pub fn power_event_from_windows_type(type_id: u32) -> Option<PowerEvent> {
    match type_id {
        0x0004 => Some(PowerEvent::Suspend),
        0x0007 => Some(PowerEvent::Resume),
        0x0010 => Some(PowerEvent::ResumeAutomatic),
        0x8001 => Some(PowerEvent::BatteryLow),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LifecycleEvent {
    Starting,
    ClipboardConnected,
    ClipboardDisconnected,
    Resuming,
    BeforeClose,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DpiScale {
    pub dpi_x: u32,
    pub dpi_y: u32,
}

impl DpiScale {
    pub fn scale_96(&self, value: i32) -> i32 {
        ((value as i64 * self.dpi_x as i64 + 96 / 2) / 96)
            .max(i32::MIN as i64)
            .min(i32::MAX as i64) as i32
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WindowFocus {
    pub active_window: usize,
    pub focus_window: usize,
    pub ditto_has_focus: bool,
    pub desktop_has_focus: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NetworkFrame {
    Start { file_count: u32 },
    DataStart { description: String, length: u64 },
    Data { bytes: Vec<u8> },
    End,
    Exit,
    RequestFiles,
}

impl NetworkFrame {
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        let (kind, payload) = match self {
            Self::Start { file_count } => (1, file_count.to_le_bytes().to_vec()),
            Self::DataStart {
                description,
                length,
            } => {
                let mut payload = (description.len().min(u16::MAX as usize) as u16)
                    .to_le_bytes()
                    .to_vec();
                payload.extend_from_slice(description.as_bytes());
                payload.extend_from_slice(&length.to_le_bytes());
                (2, payload)
            }
            Self::Data { bytes } => {
                let mut payload = (bytes.len() as u64).to_le_bytes().to_vec();
                payload.extend_from_slice(bytes);
                (3, payload)
            }
            Self::End => (4, Vec::new()),
            Self::Exit => (5, Vec::new()),
            Self::RequestFiles => (6, Vec::new()),
        };
        bytes.push(kind);
        bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&payload);
        bytes
    }

    pub fn decode(mut bytes: &[u8]) -> Result<Self, PlatformError> {
        if bytes.len() < 5 {
            return Err(PlatformError::new(
                PlatformErrorKind::InvalidInput,
                "truncated network frame",
            ));
        }
        let kind = bytes[0];
        bytes = &bytes[1..];
        let length = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
        bytes = &bytes[4..];
        if bytes.len() != length {
            return Err(PlatformError::new(
                PlatformErrorKind::InvalidInput,
                "network frame length mismatch",
            ));
        }
        match kind {
            1 if length == 4 => Ok(Self::Start {
                file_count: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            }),
            2 if length >= 10 => {
                let description_len = u16::from_le_bytes([bytes[0], bytes[1]]) as usize;
                if length < 2 + description_len + 8 {
                    return Err(PlatformError::new(
                        PlatformErrorKind::InvalidInput,
                        "truncated data-start frame",
                    ));
                }
                let description =
                    std::str::from_utf8(&bytes[2..2 + description_len]).map_err(|_| {
                        PlatformError::new(
                            PlatformErrorKind::InvalidInput,
                            "invalid UTF-8 frame description",
                        )
                    })?;
                let start = 2 + description_len;
                let length_bytes: [u8; 8] = bytes[start..start + 8].try_into().unwrap();
                Ok(Self::DataStart {
                    description: description.to_owned(),
                    length: u64::from_le_bytes(length_bytes),
                })
            }
            3 if length >= 8 => {
                let length_bytes: [u8; 8] = bytes[0..8].try_into().unwrap();
                let expected = u64::from_le_bytes(length_bytes) as usize;
                if bytes.len() != 8 + expected {
                    return Err(PlatformError::new(
                        PlatformErrorKind::InvalidInput,
                        "data payload length mismatch",
                    ));
                }
                Ok(Self::Data {
                    bytes: bytes[8..].to_vec(),
                })
            }
            4 if length == 0 => Ok(Self::End),
            5 if length == 0 => Ok(Self::Exit),
            6 if length == 0 => Ok(Self::RequestFiles),
            _ => Err(PlatformError::new(
                PlatformErrorKind::InvalidInput,
                "unknown network frame",
            )),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Friend {
    pub address: IpAddr,
    pub port: u16,
    pub name: String,
}

pub trait FriendDiscovery {
    fn friends(&self) -> Result<Vec<Friend>, PlatformError>;
}

pub struct TcpListenerService {
    listener: TcpListener,
}

impl TcpListenerService {
    pub fn bind(address: Ipv4Addr, port: u16) -> Result<Self, PlatformError> {
        let listener = TcpListener::bind(SocketAddr::new(IpAddr::V4(address), port))
            .map_err(|error| PlatformError::new(PlatformErrorKind::Io, error.to_string()))?;
        Ok(Self { listener })
    }

    pub fn accept(&self, timeout: Duration) -> Result<(TcpStream, SocketAddr), PlatformError> {
        self.listener
            .set_nonblocking(true)
            .map_err(|error| PlatformError::new(PlatformErrorKind::Io, error.to_string()))?;
        let start = Instant::now();
        loop {
            match self.listener.accept() {
                Ok(pair) => return Ok(pair),
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    if start.elapsed() >= timeout {
                        return Err(PlatformError::new(
                            PlatformErrorKind::Timeout,
                            "accept timed out",
                        ));
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(error) => {
                    return Err(PlatformError::new(PlatformErrorKind::Io, error.to_string()))
                }
            }
        }
    }
}

pub fn send_network_frame(
    stream: &mut TcpStream,
    frame: &NetworkFrame,
) -> Result<(), PlatformError> {
    let bytes = frame.encode();
    stream
        .write_all(&bytes)
        .map_err(|error| PlatformError::new(PlatformErrorKind::Io, error.to_string()))
}

pub fn receive_network_frame(stream: &mut TcpStream) -> Result<NetworkFrame, PlatformError> {
    let mut header = [0u8; 5];
    stream
        .read_exact(&mut header)
        .map_err(|error| PlatformError::new(PlatformErrorKind::Io, error.to_string()))?;
    let length = u32::from_le_bytes([header[1], header[2], header[3], header[4]]) as usize;
    let mut bytes = Vec::with_capacity(5 + length);
    bytes.extend_from_slice(&header);
    let mut payload = vec![0u8; length];
    stream
        .read_exact(&mut payload)
        .map_err(|error| PlatformError::new(PlatformErrorKind::Io, error.to_string()))?;
    bytes.extend_from_slice(&payload);
    NetworkFrame::decode(&bytes)
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SingleInstanceState {
    pub mutex_name: String,
    pub created: bool,
}

impl SingleInstanceState {
    pub fn acquire(&mut self) -> Result<(), PlatformError> {
        if self.created {
            return Err(PlatformError::new(
                PlatformErrorKind::AlreadyRunning,
                "this instance has already acquired the mutex",
            ));
        }
        self.created = true;
        Ok(())
    }
}

#[cfg(windows)]
pub mod windows {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    #[link(name = "user32")]
    extern "system" {
        fn CreateMutexW(attributes: *const u8, initial_owner: i32, name: *const u16) -> isize;
        fn GetLastError() -> u32;
        fn CloseHandle(handle: isize) -> i32;
        fn OpenClipboard(window: isize) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn EnumClipboardFormats(format: u32) -> u32;
        fn GetClipboardData(format: u32) -> isize;
        fn SetClipboardData(format: u32, memory: isize) -> isize;
        fn AddClipboardFormatListener(window: isize) -> i32;
        fn RemoveClipboardFormatListener(window: isize) -> i32;
        fn RegisterHotKey(window: isize, id: i32, modifiers: u32, key: u32) -> i32;
        fn UnregisterHotKey(window: isize, id: i32) -> i32;
        fn GetForegroundWindow() -> isize;
        fn GetFocus() -> isize;
        fn GetDpiForWindow(window: isize) -> u32;
        fn SendInput(count: u32, inputs: *const u8, size: i32) -> u32;
        fn GlobalAlloc(flags: u32, size: usize) -> isize;
        fn GlobalLock(memory: isize) -> *mut u8;
        fn GlobalUnlock(memory: isize) -> i32;
        fn GlobalSize(memory: isize) -> usize;
        fn GlobalFree(memory: isize) -> isize;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
    }

    pub struct WindowsClipboardBackend {
        window: isize,
        opened: bool,
    }

    impl WindowsClipboardBackend {
        pub fn new(window: isize) -> Self {
            Self {
                window,
                opened: false,
            }
        }
    }

    impl ClipboardBackend for WindowsClipboardBackend {
        fn open(&mut self) -> Result<(), PlatformError> {
            if unsafe { OpenClipboard(self.window) } == 0 {
                return Err(PlatformError::new(
                    PlatformErrorKind::Access,
                    "OpenClipboard failed",
                ));
            }
            self.opened = true;
            Ok(())
        }

        fn close(&mut self) -> Result<(), PlatformError> {
            if !self.opened {
                return Ok(());
            }
            if unsafe { CloseClipboard() } == 0 {
                return Err(PlatformError::new(
                    PlatformErrorKind::Access,
                    "CloseClipboard failed",
                ));
            }
            self.opened = false;
            Ok(())
        }

        fn enumerate_formats(&mut self) -> Result<Vec<u32>, PlatformError> {
            if !self.opened {
                return Err(PlatformError::new(
                    PlatformErrorKind::Access,
                    "clipboard is not open",
                ));
            }
            let mut formats = Vec::new();
            let mut format = 0;
            loop {
                format = unsafe { EnumClipboardFormats(format) };
                if format == 0 {
                    break;
                }
                formats.push(format);
            }
            Ok(formats)
        }

        fn read_format(&mut self, format: u32) -> Result<Vec<u8>, PlatformError> {
            if !self.opened {
                return Err(PlatformError::new(
                    PlatformErrorKind::Access,
                    "clipboard is not open",
                ));
            }
            if unsafe { IsClipboardFormatAvailable(format) } == 0 {
                return Err(PlatformError::new(
                    PlatformErrorKind::InvalidInput,
                    "clipboard format is unavailable",
                ));
            }
            let memory = unsafe { GetClipboardData(format) };
            if memory == 0 {
                return Err(PlatformError::new(
                    PlatformErrorKind::Access,
                    "GetClipboardData failed",
                ));
            }
            let size = unsafe { GlobalSize(memory) };
            let pointer = unsafe { GlobalLock(memory) };
            if pointer.is_null() {
                return Err(PlatformError::new(
                    PlatformErrorKind::Access,
                    "GlobalLock failed",
                ));
            }
            let bytes = unsafe { std::slice::from_raw_parts(pointer, size) }.to_vec();
            unsafe { GlobalUnlock(memory) };
            Ok(bytes)
        }

        fn write_formats(&mut self, formats: &[ClipboardPayload]) -> Result<(), PlatformError> {
            if !self.opened {
                return Err(PlatformError::new(
                    PlatformErrorKind::Access,
                    "clipboard is not open",
                ));
            }
            if unsafe { EmptyClipboard() } == 0 {
                return Err(PlatformError::new(
                    PlatformErrorKind::Access,
                    "EmptyClipboard failed",
                ));
            }
            for format in formats {
                let memory = unsafe { GlobalAlloc(0x0002, format.bytes.len()) };
                if memory == 0 {
                    return Err(PlatformError::new(
                        PlatformErrorKind::Io,
                        "GlobalAlloc failed",
                    ));
                }
                let pointer = unsafe { GlobalLock(memory) };
                if pointer.is_null() {
                    unsafe { GlobalFree(memory) };
                    return Err(PlatformError::new(
                        PlatformErrorKind::Access,
                        "GlobalLock failed",
                    ));
                }
                unsafe {
                    ptr::copy_nonoverlapping(format.bytes.as_ptr(), pointer, format.bytes.len());
                    GlobalUnlock(memory);
                }
                if unsafe { SetClipboardData(format.format, memory) } == 0 {
                    unsafe { GlobalFree(memory) };
                    return Err(PlatformError::new(
                        PlatformErrorKind::Access,
                        "SetClipboardData failed",
                    ));
                }
            }
            Ok(())
        }
    }

    pub fn wide(value: &OsStr) -> Vec<u16> {
        value.encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn acquire_named_mutex(name: &str) -> Result<isize, PlatformError> {
        let mut wide = wide(OsStr::new(name));
        let handle = unsafe { CreateMutexW(ptr::null(), 1, wide.as_mut_ptr()) };
        if handle == 0 {
            return Err(PlatformError::new(
                PlatformErrorKind::Io,
                "CreateMutexW failed",
            ));
        }
        if unsafe { GetLastError() } == 183 {
            unsafe { CloseHandle(handle) };
            return Err(PlatformError::new(
                PlatformErrorKind::AlreadyRunning,
                format!("mutex {name} is already owned"),
            ));
        }
        Ok(handle)
    }

    pub fn release_named_mutex(handle: isize) {
        unsafe { CloseHandle(handle) };
    }

    pub fn add_clipboard_listener(window: isize) -> Result<(), PlatformError> {
        if unsafe { AddClipboardFormatListener(window) } == 0 {
            Err(PlatformError::new(
                PlatformErrorKind::Access,
                "AddClipboardFormatListener failed",
            ))
        } else {
            Ok(())
        }
    }

    pub fn remove_clipboard_listener(window: isize) -> Result<(), PlatformError> {
        if unsafe { RemoveClipboardFormatListener(window) } == 0 {
            Err(PlatformError::new(
                PlatformErrorKind::Access,
                "RemoveClipboardFormatListener failed",
            ))
        } else {
            Ok(())
        }
    }

    pub fn register_hotkey(window: isize, id: i32, key: HotKey) -> Result<(), PlatformError> {
        if unsafe { RegisterHotKey(window, id, key.modifier_flags(), key.virtual_key as u32) } == 0
        {
            Err(PlatformError::new(
                PlatformErrorKind::Access,
                "RegisterHotKey failed",
            ))
        } else {
            Ok(())
        }
    }

    pub fn unregister_hotkey(window: isize, id: i32) -> Result<(), PlatformError> {
        if unsafe { UnregisterHotKey(window, id) } == 0 {
            Err(PlatformError::new(
                PlatformErrorKind::Access,
                "UnregisterHotKey failed",
            ))
        } else {
            Ok(())
        }
    }

    pub fn window_dpi(window: isize) -> DpiScale {
        let dpi = unsafe { GetDpiForWindow(window) };
        DpiScale {
            dpi_x: if dpi == 0 { 96 } else { dpi },
            dpi_y: if dpi == 0 { 96 } else { dpi },
        }
    }

    pub fn foreground_and_focus() -> WindowFocus {
        let active = unsafe { GetForegroundWindow() };
        let focus = unsafe { GetFocus() };
        WindowFocus {
            active_window: active as usize,
            focus_window: focus as usize,
            ditto_has_focus: false,
            desktop_has_focus: false,
        }
    }

    pub fn send_unicode_text(text: &str) -> Result<(), PlatformError> {
        #[repr(C)]
        struct Input {
            input_type: u32,
            data: [u64; 4],
        }
        let mut inputs = Vec::<Input>::with_capacity(text.encode_utf16().count());
        for unit in text.encode_utf16() {
            inputs.push(Input {
                input_type: 1,
                data: [unit as u64, 0x0004, 0, 0],
            });
        }
        if inputs.is_empty() {
            return Ok(());
        }
        let size = std::mem::size_of::<Input>() as i32;
        let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr().cast(), size) };
        if sent as usize != inputs.len() {
            Err(PlatformError::new(
                PlatformErrorKind::Io,
                "SendInput did not send every UTF-16 unit",
            ))
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MemoryClipboard {
        open: bool,
        formats: HashMap<u32, Vec<u8>>,
    }

    impl ClipboardBackend for MemoryClipboard {
        fn open(&mut self) -> Result<(), PlatformError> {
            self.open = true;
            Ok(())
        }
        fn close(&mut self) -> Result<(), PlatformError> {
            self.open = false;
            Ok(())
        }
        fn enumerate_formats(&mut self) -> Result<Vec<u32>, PlatformError> {
            if !self.open {
                return Err(PlatformError::new(PlatformErrorKind::Access, "not open"));
            }
            Ok(vec![13, 49270])
        }
        fn read_format(&mut self, format: u32) -> Result<Vec<u8>, PlatformError> {
            Ok(self.formats.get(&format).cloned().unwrap_or_default())
        }
        fn write_formats(&mut self, formats: &[ClipboardPayload]) -> Result<(), PlatformError> {
            for format in formats {
                self.formats.insert(format.format, format.bytes.clone());
            }
            Ok(())
        }
    }

    #[test]
    fn capture_preserves_format_payload_and_sequence() {
        let mut backend = MemoryClipboard::default();
        backend.formats.insert(13, vec![0, 1, 255]);
        backend.formats.insert(49270, "hello".as_bytes().to_vec());
        let snapshot = capture_clipboard(&mut backend, 7).unwrap();
        assert_eq!(snapshot.sequence, 7);
        assert_eq!(snapshot.formats.len(), 2);
        assert_eq!(snapshot.formats[0].bytes, vec![0, 1, 255]);
    }

    #[test]
    fn send_keys_parser_handles_named_repeat_and_enter() {
        let actions = parse_send_keys("{ENTER 3}{LEFT}").unwrap();
        assert_eq!(actions[0].key, 0x0D);
        assert_eq!(actions[0].repeat, 3);
        assert_eq!(actions[1].key, 0x25);
    }

    #[test]
    fn send_keys_rejects_unknown_and_malformed_names() {
        assert!(parse_send_keys("{NOT_A_KEY}").is_err());
        assert!(parse_send_keys("{ENTER nope}").is_err());
        assert!(parse_send_keys("{}").is_err());
    }

    #[test]
    fn hotkey_packing_round_trips_modifiers() {
        let key = HotKey {
            virtual_key: 0x43,
            shift: true,
            control: true,
            alt: true,
            win: true,
        };
        assert_eq!(hotkey_from_packed(hotkey_to_packed(key)), key);
    }

    #[test]
    fn dpi_uses_device_dpi_and_rounds_to_nearest() {
        let dpi = DpiScale {
            dpi_x: 192,
            dpi_y: 192,
        };
        assert_eq!(dpi.scale_96(11), 22);
    }

    #[test]
    fn network_frames_round_trip_binary_payload() {
        let frames = vec![
            NetworkFrame::Start { file_count: 3 },
            NetworkFrame::DataStart {
                description: "A.txt".into(),
                length: 4,
            },
            NetworkFrame::Data {
                bytes: vec![0, 1, 2, 255],
            },
            NetworkFrame::End,
            NetworkFrame::Exit,
            NetworkFrame::RequestFiles,
        ];
        for frame in frames {
            assert_eq!(NetworkFrame::decode(&frame.encode()).unwrap(), frame);
        }
    }

    #[test]
    fn network_frame_rejects_truncation_and_length_mismatch() {
        assert!(NetworkFrame::decode(&[1, 0]).is_err());
        let mut frame = NetworkFrame::Start { file_count: 1 }.encode();
        frame.pop();
        assert!(NetworkFrame::decode(&frame).is_err());
    }

    #[test]
    fn single_instance_rejects_second_acquisition() {
        let mut state = SingleInstanceState {
            mutex_name: "Ditto".into(),
            created: false,
        };
        state.acquire().unwrap();
        assert_eq!(
            state.acquire().unwrap_err().kind,
            PlatformErrorKind::AlreadyRunning
        );
    }

    #[test]
    fn tray_tooltip_is_bounded() {
        let state = TrayIconState {
            enabled: true,
            hidden: false,
            tooltip: "x".repeat(300),
        };
        assert_eq!(state.legacy_tooltip_length().chars().count(), 127);
    }

    #[test]
    fn power_event_mapping_matches_legacy_values() {
        assert_eq!(
            power_event_from_windows_type(0x0010),
            Some(PowerEvent::ResumeAutomatic)
        );
        assert_eq!(
            power_event_from_windows_type(0x0004),
            Some(PowerEvent::Suspend)
        );
        assert_eq!(power_event_from_windows_type(0xffff), None);
    }

    #[cfg(windows)]
    #[test]
    fn windows_mutex_rejects_a_second_process_instance() {
        let first = windows::acquire_named_mutex("Ditto-Phase5-Platform-Test").unwrap();
        let second = windows::acquire_named_mutex("Ditto-Phase5-Platform-Test");
        assert_eq!(second.unwrap_err().kind, PlatformErrorKind::AlreadyRunning);
        windows::release_named_mutex(first);
    }
}
