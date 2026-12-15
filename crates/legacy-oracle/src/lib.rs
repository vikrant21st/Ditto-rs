use std::ffi::CString;
use std::path::Path;

unsafe extern "C" {
    fn ditto_legacy_execute_fixture(
        path: *const std::ffi::c_char,
        sql: *const std::ffi::c_char,
    ) -> i32;
    fn ditto_legacy_main_row_count(path: *const std::ffi::c_char, row_count: *mut i64) -> i32;
}

fn path_as_c_string(path: &Path) -> Result<CString, String> {
    let path = path
        .to_str()
        .ok_or_else(|| "legacy SQLite path is not valid UTF-8".to_owned())?;
    CString::new(path).map_err(|error| error.to_string())
}

pub fn execute_fixture(path: &Path, sql: &str) -> Result<(), String> {
    let path = path_as_c_string(path)?;
    let sql = CString::new(sql).map_err(|error| error.to_string())?;
    let result = unsafe { ditto_legacy_execute_fixture(path.as_ptr(), sql.as_ptr()) };
    if result == 0 {
        Ok(())
    } else {
        Err(format!(
            "legacy SQLite fixture execution failed with code {result}"
        ))
    }
}

pub fn main_row_count(path: &Path) -> Result<i64, String> {
    let path = path_as_c_string(path)?;
    let mut row_count = 0;
    let result = unsafe { ditto_legacy_main_row_count(path.as_ptr(), &mut row_count) };
    if result == 0 {
        Ok(row_count)
    } else {
        Err(format!("legacy SQLite row count failed with code {result}"))
    }
}
