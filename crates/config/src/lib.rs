use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::fs;
#[cfg(windows)]
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
#[cfg(windows)]
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(windows)]
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(windows)]
static MIGRATION_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PreferenceValue {
    Boolean(bool),
    Integer(i64),
    Text(String),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Preferences {
    pub values: BTreeMap<String, PreferenceValue>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct IniDocument {
    lines: Vec<String>,
}

impl IniDocument {
    pub fn read(path: impl AsRef<Path>) -> Result<Self, PreferenceError> {
        let path = path.as_ref();
        let bytes = fs::read(path)
            .map_err(|error| PreferenceError::Io(format!("{}: {error}", path.display())))?;
        Self::parse(&bytes)
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, PreferenceError> {
        let text = if bytes.starts_with(&[0xFF, 0xFE]) {
            decode_utf16(&bytes[2..], true)?
        } else if bytes.starts_with(&[0xFE, 0xFF]) {
            decode_utf16(&bytes[2..], false)?
        } else {
            let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
            std::str::from_utf8(bytes)
                .map_err(|_| PreferenceError::InvalidIniEncoding)?
                .to_owned()
        };
        Ok(Self {
            lines: text.lines().map(str::to_owned).collect(),
        })
    }

    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        let mut current_section = "";
        for line in &self.lines {
            if let Some(name) = section_name(line) {
                current_section = name;
                continue;
            }
            if current_section.eq_ignore_ascii_case(section) {
                if let Some((name, value)) = line.split_once('=') {
                    if name.trim().eq_ignore_ascii_case(key) {
                        return Some(value.trim());
                    }
                }
            }
        }
        None
    }

    pub fn set(&mut self, section: &str, key: &str, value: &str) {
        let mut current_section = "";
        let mut section_start = None;
        let mut section_end = self.lines.len();
        for (index, line) in self.lines.iter().enumerate() {
            if let Some(name) = section_name(line) {
                if current_section.eq_ignore_ascii_case(section) {
                    section_end = index;
                    break;
                }
                current_section = name;
                if name.eq_ignore_ascii_case(section) {
                    section_start = Some(index);
                }
            } else if current_section.eq_ignore_ascii_case(section) {
                if let Some((name, _)) = line.split_once('=') {
                    let name = name.trim();
                    if name.eq_ignore_ascii_case(key) {
                        self.lines[index] = format!("{name}={value}");
                        return;
                    }
                }
            }
        }

        if let Some(section_start) = section_start {
            self.lines
                .insert(section_end.max(section_start + 1), format!("{key}={value}"));
        } else {
            if self.lines.last().is_some_and(|line| !line.is_empty()) {
                self.lines.push(String::new());
            }
            self.lines.push(format!("[{section}]"));
            self.lines.push(format!("{key}={value}"));
        }
    }

    pub fn to_utf16le_bytes(&self) -> Vec<u8> {
        let text = self.lines.join("\r\n");
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        bytes
    }

    pub fn write(&self, path: impl AsRef<Path>) -> Result<(), PreferenceError> {
        let path = path.as_ref();
        fs::write(path, self.to_utf16le_bytes())
            .map_err(|error| PreferenceError::Io(format!("{}: {error}", path.display())))
    }
}

fn section_name(line: &str) -> Option<&str> {
    let line = line.trim();
    line.strip_prefix('[')?.strip_suffix(']')
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> Result<String, PreferenceError> {
    if bytes.len() & 1 != 0 {
        return Err(PreferenceError::InvalidIniEncoding);
    }
    let units = bytes
        .chunks(2)
        .map(|pair| {
            let bytes = [pair[0], pair[1]];
            if little_endian {
                u16::from_le_bytes(bytes)
            } else {
                u16::from_be_bytes(bytes)
            }
        })
        .collect::<Vec<_>>();
    String::from_utf16(&units).map_err(|_| PreferenceError::InvalidIniEncoding)
}

impl Preferences {
    pub fn from_ini(document: &IniDocument) -> Self {
        let mut values = BTreeMap::new();
        let mut current_section = "";
        for line in &document.lines {
            if let Some(name) = section_name(line) {
                current_section = name;
                continue;
            }
            if !current_section.eq_ignore_ascii_case("Ditto")
                || line.trim_start().starts_with(';')
                || line.trim_start().starts_with('#')
            {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                values.insert(
                    key.trim().to_owned(),
                    PreferenceValue::Text(value.trim().to_owned()),
                );
            }
        }
        Self { values }
    }

    pub fn write_to_ini(&self, document: &mut IniDocument) {
        for (key, value) in &self.values {
            let value = match value {
                PreferenceValue::Boolean(value) => i32::from(*value).to_string(),
                PreferenceValue::Integer(value) => value.to_string(),
                PreferenceValue::Text(value) => value.clone(),
            };
            document.set("Ditto", key, &value);
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ApplicationPackage {
    Standard,
    WindowsApp,
    Chocolatey,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SettingsSource {
    Ini(PathBuf),
    Registry,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SettingsLocation {
    pub package: ApplicationPackage,
    pub executable_directory: PathBuf,
    pub app_data_directory: PathBuf,
    pub source: SettingsSource,
}

pub fn package_app_data_directory(base_directory: &Path, package: ApplicationPackage) -> PathBuf {
    let directory = match package {
        ApplicationPackage::Standard => "Ditto",
        ApplicationPackage::WindowsApp => "Ditto_WindowsApp",
        ApplicationPackage::Chocolatey => "Ditto_ChocolateyApp",
    };
    base_directory.join(directory)
}

pub fn select_settings_source(
    executable_directory: &Path,
    app_data_directory: &Path,
    package: ApplicationPackage,
) -> SettingsSource {
    let app_data_ini = app_data_directory.join("Ditto.Settings");
    match package {
        ApplicationPackage::WindowsApp | ApplicationPackage::Chocolatey => {
            return SettingsSource::Ini(app_data_ini);
        }
        ApplicationPackage::Standard => {}
    }

    let local_ini = executable_directory.join("Ditto.Settings");
    if executable_directory.join("portable").exists() || local_ini.exists() {
        return SettingsSource::Ini(local_ini);
    }
    if app_data_ini.exists() {
        return SettingsSource::Ini(app_data_ini);
    }
    SettingsSource::Registry
}

#[cfg(windows)]
pub fn discover_settings_location() -> Result<SettingsLocation, PreferenceError> {
    let executable = std::env::current_exe()
        .map_err(|error| PreferenceError::Io(format!("current executable: {error}")))?;
    let executable_directory = executable
        .parent()
        .ok_or_else(|| PreferenceError::Io("executable has no parent directory".to_owned()))?
        .to_path_buf();

    let package = if executable_directory.join("WindowsApp").exists() {
        ApplicationPackage::WindowsApp
    } else if executable_directory.join("chocolatey").exists() {
        ApplicationPackage::Chocolatey
    } else {
        ApplicationPackage::Standard
    };
    let base_app_data_directory = match package {
        ApplicationPackage::Standard => {
            windows_settings::known_folder_path(windows_settings::ROAMING_APP_DATA)?
        }
        ApplicationPackage::WindowsApp | ApplicationPackage::Chocolatey => {
            windows_settings::known_folder_path(windows_settings::LOCAL_APP_DATA)?
        }
    };
    let app_data_directory = package_app_data_directory(&base_app_data_directory, package);
    let source = select_settings_source(&executable_directory, &app_data_directory, package);

    Ok(SettingsLocation {
        package,
        executable_directory,
        app_data_directory,
        source,
    })
}

/// Reads legacy settings under `HKCU\\Software\\Ditto` into INI sections.
///
/// Unsupported registry value types are reported instead of being silently
/// dropped. The registry is never modified.
#[cfg(windows)]
pub fn read_registry_settings() -> Result<IniDocument, PreferenceError> {
    windows_settings::read_registry_settings()
}

/// Imports legacy registry settings into a new Unicode INI file.
///
/// Existing files are never replaced, and the registry remains intact so a
/// failed or incomplete migration can be retried without losing the source.
#[cfg(windows)]
pub fn migrate_registry_settings(destination: &Path) -> Result<IniDocument, PreferenceError> {
    let document = read_registry_settings()?;
    write_ini_without_replacing(destination, &document)?;
    IniDocument::read(destination)
}

/// Loads the selected settings file, importing registry settings when required.
///
/// The legacy registry remains untouched; if registry import succeeds, its
/// values are published as a new UTF-16LE INI at the standard app-data path.
#[cfg(windows)]
pub fn load_or_migrate_settings() -> Result<IniDocument, PreferenceError> {
    let location = discover_settings_location()?;
    match location.source {
        SettingsSource::Ini(path) => match IniDocument::read(&path) {
            Ok(document) => Ok(document),
            Err(error @ PreferenceError::Io(_)) => match path.try_exists() {
                Ok(false) => {
                    let document = IniDocument::default();
                    write_ini_without_replacing(&path, &document)?;
                    Ok(document)
                }
                Ok(true) => Err(error),
                Err(check_error) => Err(PreferenceError::Io(format!(
                    "{}: {check_error}",
                    path.display()
                ))),
            },
            Err(error) => Err(error),
        },
        SettingsSource::Registry => {
            migrate_registry_settings(&location.app_data_directory.join("Ditto.Settings"))
        }
    }
}

#[cfg(windows)]
fn write_ini_without_replacing(
    destination: &Path,
    document: &IniDocument,
) -> Result<(), PreferenceError> {
    if let Some(parent) = destination
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)
            .map_err(|error| PreferenceError::Io(format!("{}: {error}", parent.display())))?;
    }
    let parent = destination
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    for _ in 0..128 {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| PreferenceError::Io(error.to_string()))?
            .as_nanos();
        let sequence = MIGRATION_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temporary_path = parent.join(format!(
            ".ditto-settings-{}-{timestamp}-{sequence}.tmp",
            std::process::id()
        ));
        let mut temporary = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary_path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(PreferenceError::Io(format!(
                    "{}: {error}",
                    temporary_path.display()
                )))
            }
        };
        let write_result = temporary
            .write_all(&document.to_utf16le_bytes())
            .and_then(|()| temporary.sync_all());
        drop(temporary);
        if let Err(error) = write_result {
            let _ = fs::remove_file(&temporary_path);
            return Err(PreferenceError::Io(format!(
                "{}: {error}",
                temporary_path.display()
            )));
        }
        windows_settings::publish_new_file(&temporary_path, destination).map_err(|error| {
            let _ = fs::remove_file(&temporary_path);
            PreferenceError::Io(format!("{}: {error}", destination.display()))
        })?;
        return Ok(());
    }
    Err(PreferenceError::Io(
        "settings migration temporary-name limit reached".to_owned(),
    ))
}

pub fn expand_environment_variables(
    path: &str,
    mut lookup: impl FnMut(&str) -> Option<String>,
) -> String {
    let characters = path.chars().collect::<Vec<_>>();
    let mut expanded = String::with_capacity(path.len());
    let mut index = 0;
    while index < characters.len() {
        if characters[index] == '%' {
            if let Some(end) = characters[index + 1..]
                .iter()
                .position(|character| *character == '%')
                .map(|offset| index + 1 + offset)
            {
                let name = characters[index + 1..end].iter().collect::<String>();
                if !name.is_empty() {
                    if let Some(value) = lookup(&name) {
                        expanded.push_str(&value);
                    } else {
                        expanded.extend(characters[index..=end].iter());
                    }
                    index = end + 1;
                    continue;
                }
            }
        }
        expanded.push(characters[index]);
        index += 1;
    }
    expanded
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PreferenceError {
    ExpectedText(String),
    InvalidInteger {
        key: String,
        value: String,
    },
    InvalidIniEncoding,
    Io(String),
    IntegerOverflow(String),
    UnsupportedRegistryType {
        section: String,
        key: String,
        registry_type: u32,
    },
    InvalidRegistryValue {
        key: String,
        reason: String,
    },
}

impl fmt::Display for PreferenceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExpectedText(key) => write!(formatter, "preference {key} must be text"),
            Self::InvalidInteger { key, value } => {
                write!(formatter, "preference {key} is not an integer: {value}")
            }
            Self::InvalidIniEncoding => write!(formatter, "settings INI has invalid text encoding"),
            Self::Io(message) => write!(formatter, "settings operation failed: {message}"),
            Self::IntegerOverflow(key) => {
                write!(formatter, "preference counter overflow: {key}")
            }
            Self::UnsupportedRegistryType {
                section,
                key,
                registry_type,
            } => write!(
                formatter,
                "unsupported registry value type {registry_type} for {section}\\{key}"
            ),
            Self::InvalidRegistryValue { key, reason } => {
                write!(formatter, "invalid registry value {key}: {reason}")
            }
        }
    }
}

impl Error for PreferenceError {}

#[cfg(windows)]
mod windows_settings {
    use super::{IniDocument, PreferenceError};
    use std::ffi::c_void;
    use std::io;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::PathBuf;
    use std::ptr;

    const ERROR_SUCCESS: i32 = 0;
    const ERROR_FILE_NOT_FOUND: i32 = 2;
    const ERROR_NO_MORE_ITEMS: i32 = 259;
    const ERROR_MORE_DATA: i32 = 234;
    const KEY_READ: u32 = 0x20019;
    const REG_SZ: u32 = 1;
    const REG_EXPAND_SZ: u32 = 2;
    const REG_BINARY: u32 = 3;
    const REG_DWORD: u32 = 4;
    const REG_QWORD: u32 = 11;
    const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as isize;

    pub const ROAMING_APP_DATA: Guid = Guid {
        data1: 0x3eb685db,
        data2: 0x65f9,
        data3: 0x4cf6,
        data4: [0xa0, 0x3a, 0xe3, 0xef, 0x65, 0x72, 0x9f, 0x3d],
    };
    pub const LOCAL_APP_DATA: Guid = Guid {
        data1: 0xf1b32785,
        data2: 0x6fba,
        data3: 0x4fcf,
        data4: [0x9d, 0x55, 0x7b, 0x8e, 0x7f, 0x15, 0x70, 0x91],
    };

    #[repr(C)]
    pub struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHGetKnownFolderPath(
            folder_id: *const Guid,
            flags: u32,
            token: isize,
            path: *mut *mut u16,
        ) -> i32;
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoTaskMemFree(memory: *const c_void);
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileW(existing_file_name: *const u16, new_file_name: *const u16) -> i32;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegOpenKeyExW(
            key: isize,
            subkey: *const u16,
            options: u32,
            desired_access: u32,
            result: *mut isize,
        ) -> i32;
        fn RegCloseKey(key: isize) -> i32;
        fn RegEnumKeyExW(
            key: isize,
            index: u32,
            name: *mut u16,
            name_length: *mut u32,
            reserved: *mut u32,
            class: *mut u16,
            class_length: *mut u32,
            last_write: *mut FileTime,
        ) -> i32;
        fn RegEnumValueW(
            key: isize,
            index: u32,
            name: *mut u16,
            name_length: *mut u32,
            reserved: *mut u32,
            value_type: *mut u32,
            data: *mut u8,
            data_length: *mut u32,
        ) -> i32;
    }

    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    struct RegistryKey(isize);

    impl RegistryKey {
        fn open(parent: isize, subkey: &[u16]) -> Result<Self, i32> {
            let mut key = 0;
            // SAFETY: subkey is NUL-terminated and key points to writable storage.
            let result = unsafe { RegOpenKeyExW(parent, subkey.as_ptr(), 0, KEY_READ, &mut key) };
            if result == ERROR_SUCCESS {
                Ok(Self(key))
            } else {
                Err(result)
            }
        }
    }

    impl Drop for RegistryKey {
        fn drop(&mut self) {
            // SAFETY: this wrapper owns the handle returned by RegOpenKeyExW.
            unsafe {
                RegCloseKey(self.0);
            }
        }
    }

    pub fn known_folder_path(folder_id: Guid) -> Result<PathBuf, PreferenceError> {
        let mut path = ptr::null_mut();
        // SAFETY: path is a valid out pointer and folder_id remains alive for the call.
        let result = unsafe { SHGetKnownFolderPath(&folder_id, 0, 0, &mut path) };
        if result < 0 {
            return Err(PreferenceError::Io(format!(
                "SHGetKnownFolderPath failed with HRESULT 0x{:08X}",
                result as u32
            )));
        }
        if path.is_null() {
            return Err(PreferenceError::Io(
                "SHGetKnownFolderPath returned a null path".to_owned(),
            ));
        }

        let mut length = 0;
        // SAFETY: SHGetKnownFolderPath returns a NUL-terminated UTF-16 string.
        unsafe {
            while *path.add(length) != 0 {
                length += 1;
            }
        }
        // SAFETY: the UTF-16 buffer is valid through its terminator.
        let value = unsafe { std::slice::from_raw_parts(path, length) };
        let result = PathBuf::from(std::ffi::OsString::from_wide(value));
        // SAFETY: path was allocated by SHGetKnownFolderPath.
        unsafe {
            CoTaskMemFree(path.cast());
        }
        Ok(result)
    }

    pub fn publish_new_file(
        source: &std::path::Path,
        destination: &std::path::Path,
    ) -> io::Result<()> {
        let source = source
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect::<Vec<_>>();
        let destination = destination
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect::<Vec<_>>();
        // SAFETY: both paths are NUL-terminated UTF-16 strings.
        if unsafe { MoveFileW(source.as_ptr(), destination.as_ptr()) } != 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    pub fn read_registry_settings() -> Result<IniDocument, PreferenceError> {
        let root_path = wide_null("Software\\Ditto");
        let root = match RegistryKey::open(HKEY_CURRENT_USER, &root_path) {
            Ok(key) => key,
            Err(ERROR_FILE_NOT_FOUND) => return Ok(IniDocument::default()),
            Err(code) => return Err(registry_error("open HKCU\\Software\\Ditto", code)),
        };
        let mut document = IniDocument::default();
        read_registry_tree(root.0, "Ditto", &mut document)?;
        Ok(document)
    }

    fn read_registry_tree(
        key: isize,
        section: &str,
        document: &mut IniDocument,
    ) -> Result<(), PreferenceError> {
        read_values(key, section, document)?;
        let mut index = 0;
        loop {
            let mut name = vec![0_u16; 256];
            let mut name_length = name.len() as u32;
            // SAFETY: buffers and length pointers are valid; optional parameters are null.
            let result = unsafe {
                RegEnumKeyExW(
                    key,
                    index,
                    name.as_mut_ptr(),
                    &mut name_length,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                )
            };
            if result == ERROR_NO_MORE_ITEMS {
                break;
            }
            if result == ERROR_MORE_DATA {
                name.resize(name.len() * 2, 0);
                name_length = name.len() as u32;
                // SAFETY: the resized name buffer and output length are valid.
                let retry = unsafe {
                    RegEnumKeyExW(
                        key,
                        index,
                        name.as_mut_ptr(),
                        &mut name_length,
                        ptr::null_mut(),
                        ptr::null_mut(),
                        ptr::null_mut(),
                        ptr::null_mut(),
                    )
                };
                if retry != ERROR_SUCCESS {
                    return Err(registry_error(section, retry));
                }
            } else if result != ERROR_SUCCESS {
                return Err(registry_error(section, result));
            }

            let child_name =
                String::from_utf16(&name[..name_length as usize]).map_err(|error| {
                    PreferenceError::InvalidRegistryValue {
                        key: section.to_owned(),
                        reason: error.to_string(),
                    }
                })?;
            let child_section = if section.eq_ignore_ascii_case("Ditto") {
                child_name.clone()
            } else {
                format!("{section}\\{child_name}")
            };
            let child_path = wide_null(&child_name);
            let child = RegistryKey::open(key, &child_path)
                .map_err(|code| registry_error(&child_section, code))?;
            read_registry_tree(child.0, &child_section, document)?;
            index += 1;
        }
        Ok(())
    }

    fn read_values(
        key: isize,
        section: &str,
        document: &mut IniDocument,
    ) -> Result<(), PreferenceError> {
        let mut index = 0;
        loop {
            let mut name = vec![0_u16; 256];
            let mut name_length = name.len() as u32;
            let mut data = vec![0_u8; 1024];
            let mut data_length = data.len() as u32;
            let mut value_type = 0;
            // SAFETY: output buffers and pointers are valid for the declared lengths.
            let mut result = unsafe {
                RegEnumValueW(
                    key,
                    index,
                    name.as_mut_ptr(),
                    &mut name_length,
                    ptr::null_mut(),
                    &mut value_type,
                    data.as_mut_ptr(),
                    &mut data_length,
                )
            };
            if result == ERROR_NO_MORE_ITEMS {
                break;
            }
            if result == ERROR_MORE_DATA {
                name.resize((name_length as usize).max(name.len() * 2), 0);
                data.resize((data_length as usize).max(data.len() * 2), 0);
                name_length = name.len() as u32;
                data_length = data.len() as u32;
                // SAFETY: resized buffers and output pointers are valid for retry.
                result = unsafe {
                    RegEnumValueW(
                        key,
                        index,
                        name.as_mut_ptr(),
                        &mut name_length,
                        ptr::null_mut(),
                        &mut value_type,
                        data.as_mut_ptr(),
                        &mut data_length,
                    )
                };
            }
            if result != ERROR_SUCCESS {
                return Err(registry_error(section, result));
            }

            let value_name =
                String::from_utf16(&name[..name_length as usize]).map_err(|error| {
                    PreferenceError::InvalidRegistryValue {
                        key: section.to_owned(),
                        reason: error.to_string(),
                    }
                })?;
            if value_name.is_empty() {
                return Err(PreferenceError::InvalidRegistryValue {
                    key: section.to_owned(),
                    reason: "default registry values have no INI key".to_owned(),
                });
            }
            let value_data = &data[..data_length as usize];
            if section.eq_ignore_ascii_case("Ditto")
                && value_name.eq_ignore_ascii_case("DisplayFont6")
                && value_type == REG_BINARY
            {
                convert_legacy_font(document, value_data)?;
            } else {
                let value = registry_value_to_string(section, &value_name, value_type, value_data)?;
                document.set(section, &value_name, &value);
            }
            index += 1;
        }
        Ok(())
    }

    fn convert_legacy_font(document: &mut IniDocument, data: &[u8]) -> Result<(), PreferenceError> {
        const LOGFONTW_SIZE: usize = 92;
        if data.len() != LOGFONTW_SIZE {
            return Err(PreferenceError::InvalidRegistryValue {
                key: "Ditto\\DisplayFont6".to_owned(),
                reason: format!(
                    "expected a {LOGFONTW_SIZE}-byte LOGFONTW value, got {} bytes",
                    data.len()
                ),
            });
        }

        for (index, key) in ["Height", "Width", "Escapement", "Orientation", "Weight"]
            .into_iter()
            .enumerate()
        {
            let offset = index * 4;
            let value = i32::from_le_bytes(
                data[offset..offset + 4]
                    .try_into()
                    .expect("validated LOGFONTW size"),
            );
            document.set("DisplayFont6", key, &value.to_string());
        }
        for (index, key) in [
            "Italic",
            "Underline",
            "StrikeOut",
            "CharSet",
            "OutPrecision",
            "ClipPrecision",
            "Quality",
            "PitchAndFamily",
        ]
        .into_iter()
        .enumerate()
        {
            document.set("DisplayFont6", key, &data[20 + index].to_string());
        }
        let (face_name_pairs, _) = data[28..].as_chunks::<2>();
        let face_name = face_name_pairs
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .take_while(|unit| *unit != 0)
            .collect::<Vec<_>>();
        let face_name = String::from_utf16(&face_name).map_err(|error| {
            PreferenceError::InvalidRegistryValue {
                key: "Ditto\\DisplayFont6".to_owned(),
                reason: error.to_string(),
            }
        })?;
        document.set("DisplayFont6", "FaceName", &face_name);
        Ok(())
    }

    fn registry_value_to_string(
        section: &str,
        key: &str,
        value_type: u32,
        data: &[u8],
    ) -> Result<String, PreferenceError> {
        match value_type {
            REG_SZ | REG_EXPAND_SZ => {
                if data.len() & 1 != 0 {
                    return Err(PreferenceError::InvalidRegistryValue {
                        key: format!("{section}\\{key}"),
                        reason: "UTF-16 registry string has an odd byte count".to_owned(),
                    });
                }
                let (unit_pairs, _) = data.as_chunks::<2>();
                let units = unit_pairs
                    .iter()
                    .map(|pair| u16::from_le_bytes(*pair))
                    .take_while(|unit| *unit != 0)
                    .collect::<Vec<_>>();
                String::from_utf16(&units).map_err(|error| PreferenceError::InvalidRegistryValue {
                    key: format!("{section}\\{key}"),
                    reason: error.to_string(),
                })
            }
            REG_DWORD if data.len() == 4 => {
                Ok(i32::from_le_bytes(data.try_into().expect("checked DWORD length")).to_string())
            }
            REG_QWORD if data.len() == 8 => {
                Ok(u64::from_le_bytes(data.try_into().expect("checked QWORD length")).to_string())
            }
            REG_DWORD | REG_QWORD => Err(PreferenceError::InvalidRegistryValue {
                key: format!("{section}\\{key}"),
                reason: "integer registry value has an invalid byte count".to_owned(),
            }),
            _ => Err(PreferenceError::UnsupportedRegistryType {
                section: section.to_owned(),
                key: key.to_owned(),
                registry_type: value_type,
            }),
        }
    }

    fn wide_null(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn registry_error(operation: &str, code: i32) -> PreferenceError {
        PreferenceError::Io(format!(
            "{operation}: {}",
            io::Error::from_raw_os_error(code)
        ))
    }

    #[cfg(test)]
    mod tests {
        use super::{convert_legacy_font, registry_value_to_string, REG_DWORD};
        use crate::{IniDocument, PreferenceError};

        #[test]
        fn legacy_font_registry_blob_becomes_profile_ini_fields() {
            let mut font = [0_u8; 92];
            font[0..4].copy_from_slice(&(-13_i32).to_le_bytes());
            font[16..20].copy_from_slice(&400_i32.to_le_bytes());
            font[23] = 1;
            font[28..44].copy_from_slice(
                &"Segoe UI"
                    .encode_utf16()
                    .flat_map(u16::to_le_bytes)
                    .collect::<Vec<_>>(),
            );
            let mut document = IniDocument::default();

            convert_legacy_font(&mut document, &font).expect("convert font registry value");

            assert_eq!(document.get("DisplayFont6", "Height"), Some("-13"));
            assert_eq!(document.get("DisplayFont6", "Weight"), Some("400"));
            assert_eq!(document.get("DisplayFont6", "CharSet"), Some("1"));
            assert_eq!(document.get("DisplayFont6", "FaceName"), Some("Segoe UI"));
        }

        #[test]
        fn registry_integer_types_preserve_legacy_signed_dword_values() {
            assert_eq!(
                registry_value_to_string("Ditto", "Sentinel", REG_DWORD, &u32::MAX.to_le_bytes()),
                Ok("-1".to_owned())
            );
            assert!(matches!(
                registry_value_to_string("Ditto", "Binary", 3, &[1, 2]),
                Err(PreferenceError::UnsupportedRegistryType { .. })
            ));
        }
    }
}

fn integer_preference(preferences: &Preferences, key: &str) -> Result<i64, PreferenceError> {
    match preferences.values.get(key) {
        None => Ok(0),
        Some(PreferenceValue::Integer(value)) => Ok(*value),
        Some(PreferenceValue::Boolean(value)) => Ok(i64::from(*value)),
        Some(PreferenceValue::Text(value)) => {
            value
                .trim()
                .parse()
                .map_err(|_| PreferenceError::InvalidInteger {
                    key: key.to_owned(),
                    value: value.clone(),
                })
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DatabasePreferences {
    pub path: String,
}

impl DatabasePreferences {
    pub fn load(preferences: &Preferences) -> Result<Self, PreferenceError> {
        let path = match preferences.values.get("DBPath3") {
            None => String::new(),
            Some(PreferenceValue::Text(path)) => path.clone(),
            Some(_) => return Err(PreferenceError::ExpectedText("DBPath3".to_owned())),
        };
        Ok(Self { path })
    }

    pub fn store(&self, preferences: &mut Preferences) {
        preferences.values.insert(
            "DBPath3".to_owned(),
            PreferenceValue::Text(self.path.clone()),
        );
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct UsageStatistics {
    pub trip_copies: i64,
    pub trip_pastes: i64,
    pub trip_date: i64,
    pub total_copies: i64,
    pub total_pastes: i64,
    pub total_date: i64,
}

impl UsageStatistics {
    pub fn load(preferences: &Preferences) -> Result<Self, PreferenceError> {
        Ok(Self {
            trip_copies: integer_preference(preferences, "TripCopies")?,
            trip_pastes: integer_preference(preferences, "TripPastes")?,
            trip_date: integer_preference(preferences, "TripDate")?,
            total_copies: integer_preference(preferences, "TotalCopies")?,
            total_pastes: integer_preference(preferences, "TotalPastes")?,
            total_date: integer_preference(preferences, "TotalDate")?,
        })
    }

    pub fn record_copy_at(&mut self, now_unix_seconds: i64) -> Result<(), PreferenceError> {
        let trip_copies = increment(self.trip_copies, "TripCopies")?;
        let total_copies = increment(self.total_copies, "TotalCopies")?;
        self.trip_copies = trip_copies;
        self.total_copies = total_copies;
        if self.trip_date == 0 {
            self.trip_date = now_unix_seconds;
        }
        if self.total_date == 0 {
            self.total_date = now_unix_seconds;
        }
        Ok(())
    }

    pub fn record_paste_at(&mut self, now_unix_seconds: i64) -> Result<(), PreferenceError> {
        let trip_pastes = increment(self.trip_pastes, "TripPastes")?;
        let total_pastes = increment(self.total_pastes, "TotalPastes")?;
        self.trip_pastes = trip_pastes;
        self.total_pastes = total_pastes;
        if self.trip_date == 0 {
            self.trip_date = now_unix_seconds;
        }
        if self.total_date == 0 {
            self.total_date = now_unix_seconds;
        }
        Ok(())
    }

    pub fn reset_trip(&mut self) {
        self.trip_copies = 0;
        self.trip_pastes = 0;
        self.trip_date = 0;
    }

    pub fn store(self, preferences: &mut Preferences) {
        for (key, value) in [
            ("TripCopies", self.trip_copies),
            ("TripPastes", self.trip_pastes),
            ("TripDate", self.trip_date),
            ("TotalCopies", self.total_copies),
            ("TotalPastes", self.total_pastes),
            ("TotalDate", self.total_date),
        ] {
            preferences
                .values
                .insert(key.to_owned(), PreferenceValue::Integer(value));
        }
    }
}

fn increment(value: i64, key: &str) -> Result<i64, PreferenceError> {
    value
        .checked_add(1)
        .ok_or_else(|| PreferenceError::IntegerOverflow(key.to_owned()))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ApplicationSessionState {
    pub started_at: i64,
    pub clips_sent: i64,
    pub clips_received: i64,
}

impl ApplicationSessionState {
    pub fn new(started_at: i64) -> Self {
        Self {
            started_at,
            clips_sent: 0,
            clips_received: 0,
        }
    }

    pub fn record_sent(&mut self) -> Result<(), PreferenceError> {
        self.clips_sent = increment(self.clips_sent, "clips_sent")?;
        Ok(())
    }

    pub fn record_received(&mut self) -> Result<(), PreferenceError> {
        self.clips_received = increment(self.clips_received, "clips_received")?;
        Ok(())
    }

    pub fn elapsed_seconds(self, now_unix_seconds: i64) -> i64 {
        now_unix_seconds.saturating_sub(self.started_at)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        expand_environment_variables, package_app_data_directory, select_settings_source,
        ApplicationPackage, ApplicationSessionState, DatabasePreferences, IniDocument,
        PreferenceError, PreferenceValue, Preferences, SettingsSource, UsageStatistics,
    };
    use std::path::PathBuf;

    fn temporary_directory() -> PathBuf {
        let unique_id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock before Unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("ditto-config-{}-{unique_id}", std::process::id()))
    }

    #[test]
    fn settings_source_selection_matches_legacy_layout_precedence() {
        let root = temporary_directory();
        let executable_directory = root.join("app");
        let app_data_directory = root.join("app-data");
        std::fs::create_dir_all(&executable_directory).expect("create app directory");
        std::fs::create_dir_all(&app_data_directory).expect("create app-data directory");

        assert_eq!(
            select_settings_source(
                &executable_directory,
                &app_data_directory,
                ApplicationPackage::Standard
            ),
            SettingsSource::Registry
        );

        let app_data_ini = app_data_directory.join("Ditto.Settings");
        std::fs::write(&app_data_ini, []).expect("create app-data settings");
        assert_eq!(
            select_settings_source(
                &executable_directory,
                &app_data_directory,
                ApplicationPackage::Standard
            ),
            SettingsSource::Ini(app_data_ini.clone())
        );

        let local_ini = executable_directory.join("Ditto.Settings");
        std::fs::write(&local_ini, []).expect("create local settings");
        assert_eq!(
            select_settings_source(
                &executable_directory,
                &app_data_directory,
                ApplicationPackage::Standard
            ),
            SettingsSource::Ini(local_ini.clone())
        );

        std::fs::remove_file(local_ini).expect("remove local settings");
        std::fs::write(executable_directory.join("portable"), []).expect("create portable marker");
        assert_eq!(
            select_settings_source(
                &executable_directory,
                &app_data_directory,
                ApplicationPackage::Standard
            ),
            SettingsSource::Ini(executable_directory.join("Ditto.Settings"))
        );
        assert_eq!(
            select_settings_source(
                &executable_directory,
                &app_data_directory,
                ApplicationPackage::WindowsApp
            ),
            SettingsSource::Ini(app_data_ini)
        );
        std::fs::remove_dir_all(root).expect("remove temporary settings directories");
    }

    #[test]
    fn package_app_data_paths_match_legacy_distribution_layouts() {
        let base = PathBuf::from("C:\\Users\\user\\AppData");
        assert_eq!(
            package_app_data_directory(&base, ApplicationPackage::Standard),
            base.join("Ditto")
        );
        assert_eq!(
            package_app_data_directory(&base, ApplicationPackage::WindowsApp),
            base.join("Ditto_WindowsApp")
        );
        assert_eq!(
            package_app_data_directory(&base, ApplicationPackage::Chocolatey),
            base.join("Ditto_ChocolateyApp")
        );
    }

    #[test]
    fn environment_expansion_preserves_unknown_variables() {
        let result =
            expand_environment_variables("%APPDATA%\\Ditto\\%MISSING%", |name| match name {
                "APPDATA" => Some("C:\\Users\\user\\AppData".to_owned()),
                _ => None,
            });
        assert_eq!(result, "C:\\Users\\user\\AppData\\Ditto\\%MISSING%");
    }

    #[test]
    fn unicode_ini_preferences_round_trip_without_discarding_other_settings() {
        let fixture = include_bytes!("../../legacy-oracle/fixtures/preferences.ini");
        let mut document = IniDocument::parse(fixture).expect("parse settings fixture");
        let mut preferences = Preferences::from_ini(&document);
        preferences.values.insert(
            "DBPath3".to_owned(),
            PreferenceValue::Text("C:\\Users\\\u{6d4b}\u{8bd5}\\Ditto.db".to_owned()),
        );
        preferences.write_to_ini(&mut document);

        let encoded = document.to_utf16le_bytes();
        let reparsed = IniDocument::parse(&encoded).expect("parse UTF-16 settings");
        let reloaded = Preferences::from_ini(&reparsed);
        assert_eq!(
            reloaded.values.get("DBPath3"),
            Some(&PreferenceValue::Text(
                "C:\\Users\\\u{6d4b}\u{8bd5}\\Ditto.db".to_owned()
            ))
        );
        assert_eq!(reparsed.get("Ditto", "HotKey"), Some("Ctrl+`"));
        assert_eq!(reparsed.get("Ditto", "Database"), Some("Ditto.db"));

        let unique_id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock before Unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "ditto-config-{}-{unique_id}.ini",
            std::process::id()
        ));
        document.write(&path).expect("write UTF-16 settings");
        let on_disk = IniDocument::read(&path).expect("read UTF-16 settings");
        assert_eq!(on_disk, document);
        std::fs::remove_file(path).expect("remove temporary settings");
    }

    #[test]
    fn database_path_preference_round_trips_without_changing_other_values() {
        let mut preferences = Preferences::default();
        preferences.values.insert(
            "KeepExisting".to_owned(),
            PreferenceValue::Text("value".to_owned()),
        );
        let settings = DatabasePreferences {
            path: "%APPDATA%\\Ditto\\Ditto.db".to_owned(),
        };
        settings.store(&mut preferences);

        assert_eq!(DatabasePreferences::load(&preferences), Ok(settings));
        assert_eq!(
            preferences.values.get("KeepExisting"),
            Some(&PreferenceValue::Text("value".to_owned()))
        );
    }

    #[test]
    fn usage_statistics_update_counts_and_start_dates_like_legacy_options() {
        let mut preferences = Preferences::default();
        preferences.values.insert(
            "TotalCopies".to_owned(),
            PreferenceValue::Text("4".to_owned()),
        );
        preferences
            .values
            .insert("TripCopies".to_owned(), PreferenceValue::Integer(2));
        let mut stats = UsageStatistics::load(&preferences).expect("load usage counters");

        stats.record_copy_at(1_800_000_000).expect("record copy");
        stats.record_paste_at(1_800_000_100).expect("record paste");
        assert_eq!(stats.trip_copies, 3);
        assert_eq!(stats.total_copies, 5);
        assert_eq!(stats.trip_pastes, 1);
        assert_eq!(stats.total_pastes, 1);
        assert_eq!(stats.trip_date, 1_800_000_000);
        assert_eq!(stats.total_date, 1_800_000_000);

        stats.store(&mut preferences);
        assert_eq!(
            UsageStatistics::load(&preferences).expect("reload usage counters"),
            stats
        );
        stats.reset_trip();
        assert_eq!(stats.trip_copies, 0);
        assert_eq!(stats.trip_pastes, 0);
        assert_eq!(stats.trip_date, 0);
        assert_eq!(stats.total_copies, 5);
    }

    #[test]
    fn invalid_counter_values_and_counter_overflow_are_reported() {
        let mut preferences = Preferences::default();
        preferences.values.insert(
            "TripCopies".to_owned(),
            PreferenceValue::Text("not a number".to_owned()),
        );
        assert!(matches!(
            UsageStatistics::load(&preferences),
            Err(PreferenceError::InvalidInteger { .. })
        ));

        let mut session = ApplicationSessionState::new(100);
        session.record_sent().expect("record sent clip");
        session.record_received().expect("record received clip");
        assert_eq!(session.elapsed_seconds(150), 50);
        assert_eq!(session.elapsed_seconds(90), -10);
        assert_eq!(session.clips_sent, 1);
        assert_eq!(session.clips_received, 1);

        let mut overflowing = UsageStatistics {
            total_copies: i64::MAX,
            ..UsageStatistics::default()
        };
        assert_eq!(
            overflowing.record_copy_at(1_800_000_000),
            Err(PreferenceError::IntegerOverflow("TotalCopies".to_owned()))
        );
        assert_eq!(overflowing.trip_copies, 0);
        assert_eq!(overflowing.total_copies, i64::MAX);
    }
}
