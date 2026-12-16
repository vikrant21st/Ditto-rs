use ditto_data_formats::{ClipboardPayload, DtoFormatPayload, DtoV1};
use flate2::read::GzDecoder;
use flate2::read::ZlibDecoder;
use flate2::write::GzEncoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use std::error::Error;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::io::copy;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static TEMP_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

const CURRENT_SCHEMA: &str = "
CREATE TABLE Main(
    lID INTEGER PRIMARY KEY AUTOINCREMENT,
    lDate INTEGER,
    mText TEXT,
    lShortCut INTEGER,
    lDontAutoDelete INTEGER,
    CRC INTEGER,
    bIsGroup INTEGER,
    lParentID INTEGER,
    QuickPasteText TEXT,
    clipOrder REAL,
    clipGroupOrder REAL,
    globalShortCut INTEGER,
    lastPasteDate INTEGER,
    stickyClipOrder REAL,
    stickyClipGroupOrder REAL,
    MoveToGroupShortCut INTEGER,
    GlobalMoveToGroupShortCut INTEGER
);
CREATE TABLE Data(
    lID INTEGER PRIMARY KEY AUTOINCREMENT,
    lParentID INTEGER,
    strClipBoardFormat TEXT,
    ooData BLOB
);
CREATE TABLE Types(
    lID INTEGER PRIMARY KEY AUTOINCREMENT,
    TypeText TEXT
);
CREATE UNIQUE INDEX Main_ID ON Main(lID ASC);
CREATE UNIQUE INDEX Data_ID ON Data(lID ASC);
CREATE INDEX Main_ClipOrder ON Main(clipOrder DESC);
CREATE INDEX Main_ClipGroupOrder ON Main(clipGroupOrder DESC);
CREATE INDEX Main_ParentId ON Main(lParentID DESC);
CREATE INDEX Main_IsGroup ON Main(bIsGroup DESC);
CREATE TRIGGER delete_data_trigger BEFORE DELETE ON Main FOR EACH ROW
BEGIN
    INSERT INTO MainDeletes VALUES(old.lID, datetime('now'));
END;
CREATE TABLE CopyBuffers(
    lID INTEGER PRIMARY KEY AUTOINCREMENT,
    lClipID INTEGER,
    lCopyBuffer INTEGER
);
CREATE TABLE MainDeletes(
    clipID INTEGER,
    modifiedDate
);
CREATE TRIGGER MainDeletes_delete_data_trigger BEFORE DELETE ON MainDeletes FOR EACH ROW
BEGIN
    DELETE FROM CopyBuffers WHERE lClipID = old.clipID;
    DELETE FROM Data WHERE lParentID = old.clipID;
END;
CREATE INDEX Data_ParentId_Format
    ON Data(lParentID COLLATE BINARY ASC, strClipBoardFormat COLLATE NOCASE ASC);
CREATE INDEX Main_TopLevelParentID
    ON Main(lParentId ASC, stickyClipOrder DESC, bIsGroup ASC, clipOrder DESC);
CREATE INDEX Main_TopLevel
    ON Main(stickyClipOrder DESC, bIsGroup ASC, clipOrder DESC);
CREATE INDEX Main_InGroup2
    ON Main(lParentId ASC, stickyClipGroupOrder DESC, bIsGroup ASC, clipGroupOrder DESC);
CREATE INDEX Main_ShortCut2 ON Main(lShortCut DESC, globalShortCut DESC);
CREATE INDEX Main_MoveToGroup
    ON Main(MoveToGroupShortCut DESC, GlobalMoveToGroupShortCut DESC);
CREATE INDEX Main_CRC ON Main(CRC ASC);
";

#[derive(Debug)]
pub enum DatabaseError {
    Sqlite(rusqlite::Error),
    NonEmptyDatabase,
    MissingTable(String),
    MissingColumn { table: String, column: String },
    ClipNotFound(i64),
    InvalidDatabase(String),
    Io(io::Error),
    FallbackCreationFailed { preferred: String, fallback: String },
}

impl fmt::Display for DatabaseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sqlite(error) => write!(formatter, "SQLite error: {error}"),
            Self::NonEmptyDatabase => {
                write!(
                    formatter,
                    "refusing to create Ditto schema in a non-empty database"
                )
            }
            Self::MissingTable(table) => {
                write!(formatter, "required database table is missing: {table}")
            }
            Self::MissingColumn { table, column } => {
                write!(
                    formatter,
                    "required database column is missing: {table}.{column}"
                )
            }
            Self::ClipNotFound(id) => write!(formatter, "clip does not exist: {id}"),
            Self::InvalidDatabase(reason) => write!(formatter, "invalid Ditto database: {reason}"),
            Self::Io(error) => write!(formatter, "database file operation failed: {error}"),
            Self::FallbackCreationFailed {
                preferred,
                fallback,
            } => write!(
                formatter,
                "database creation failed at {preferred} and fallback also failed: {fallback}"
            ),
        }
    }
}

impl Error for DatabaseError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Sqlite(error) => Some(error),
            Self::NonEmptyDatabase
            | Self::MissingTable(_)
            | Self::MissingColumn { .. }
            | Self::ClipNotFound(_)
            | Self::InvalidDatabase(_)
            | Self::FallbackCreationFailed { .. } => None,
            Self::Io(error) => Some(error),
        }
    }
}

impl From<rusqlite::Error> for DatabaseError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl From<io::Error> for DatabaseError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DuplicatePolicy {
    Allow,
    RejectMatchingChecksum,
    RejectBackToBack {
        previous_clip_id: i64,
        previous_checksum: i64,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InsertOutcome {
    Inserted(i64),
    Duplicate(i64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct NewClip<'a> {
    pub date: i64,
    pub text: &'a str,
    pub shortcut: i64,
    pub dont_auto_delete: bool,
    pub checksum: i64,
    pub parent_id: i64,
    pub quick_paste_text: &'a str,
    pub clip_order: f64,
    pub clip_group_order: f64,
    pub global_shortcut: bool,
    pub last_paste_date: i64,
    pub sticky_clip_order: f64,
    pub sticky_clip_group_order: f64,
    pub move_to_group_shortcut: i64,
    pub global_move_to_group_shortcut: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClipUpdate<'a> {
    pub text: &'a str,
    pub shortcut: i64,
    pub dont_auto_delete: bool,
    pub parent_id: i64,
    pub quick_paste_text: &'a str,
    pub clip_order: f64,
    pub clip_group_order: f64,
    pub global_shortcut: bool,
    pub sticky_clip_order: f64,
    pub sticky_clip_group_order: f64,
    pub move_to_group_shortcut: i64,
    pub global_move_to_group_shortcut: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DatabaseCounts {
    pub main_rows: i64,
    pub format_rows: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DatabaseOpenMode {
    ReadOnly,
    ReadWrite,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DatabasePathRoot {
    NetworkShare,
    Drive(char),
    Other,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EnsureDatabaseOutcome {
    Existing(PathBuf),
    Created(PathBuf),
    Deferred(PathBuf),
}

fn has_user_objects(connection: &Connection) -> rusqlite::Result<bool> {
    connection.query_row(
        "SELECT EXISTS(
            SELECT 1 FROM sqlite_schema
            WHERE name NOT LIKE 'sqlite_%'
        )",
        [],
        |row| row.get(0),
    )
}

fn table_exists(connection: &Connection, table: &str) -> rusqlite::Result<bool> {
    connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = ?1)",
        [table],
        |row| row.get(0),
    )
}

fn column_exists(connection: &Connection, table: &str, column: &str) -> rusqlite::Result<bool> {
    connection.query_row(
        "SELECT EXISTS(
            SELECT 1 FROM pragma_table_info(?1) WHERE name = ?2
        )",
        [table, column],
        |row| row.get(0),
    )
}

fn require_table(connection: &Connection, table: &str) -> Result<(), DatabaseError> {
    if table_exists(connection, table)? {
        Ok(())
    } else {
        Err(DatabaseError::MissingTable(table.to_owned()))
    }
}

fn require_column(connection: &Connection, table: &str, column: &str) -> Result<(), DatabaseError> {
    if column_exists(connection, table, column)? {
        Ok(())
    } else {
        Err(DatabaseError::MissingColumn {
            table: table.to_owned(),
            column: column.to_owned(),
        })
    }
}

fn validate_base_schema(connection: &Connection) -> Result<(), DatabaseError> {
    for table in ["Main", "Data", "Types"] {
        require_table(connection, table)?;
    }
    for column in [
        "lID",
        "lDate",
        "mText",
        "lShortCut",
        "lDontAutoDelete",
        "CRC",
        "bIsGroup",
        "lParentID",
        "QuickPasteText",
    ] {
        require_column(connection, "Main", column)?;
    }
    for column in ["lID", "lParentID", "strClipBoardFormat", "ooData"] {
        require_column(connection, "Data", column)?;
    }
    for column in ["lID", "TypeText"] {
        require_column(connection, "Types", column)?;
    }
    Ok(())
}

fn add_column_if_missing(
    connection: &Connection,
    table: &str,
    column: &str,
    declaration: &str,
) -> Result<bool, DatabaseError> {
    if column_exists(connection, table, column)? {
        return Ok(false);
    }
    connection.execute_batch(&format!(
        "ALTER TABLE {table} ADD COLUMN {column} {declaration}"
    ))?;
    Ok(true)
}

/// Creates the current Ditto schema in an empty SQLite database.
///
/// Existing schema objects are left untouched and reported as an error.
pub fn create_schema(connection: &mut Connection) -> Result<(), DatabaseError> {
    if has_user_objects(connection)? {
        return Err(DatabaseError::NonEmptyDatabase);
    }

    connection.execute_batch("PRAGMA auto_vacuum = 1;")?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if has_user_objects(&transaction)? {
        return Err(DatabaseError::NonEmptyDatabase);
    }
    transaction.execute_batch(CURRENT_SCHEMA)?;
    transaction.commit()?;
    Ok(())
}

/// Checks that the database has the columns required by the current core.
///
/// This function does not modify or upgrade the database.
pub fn validate_current_schema(connection: &Connection) -> Result<(), DatabaseError> {
    validate_base_schema(connection)?;
    for column in [
        "clipOrder",
        "clipGroupOrder",
        "globalShortCut",
        "lastPasteDate",
        "stickyClipOrder",
        "stickyClipGroupOrder",
        "MoveToGroupShortCut",
        "GlobalMoveToGroupShortCut",
    ] {
        require_column(connection, "Main", column)?;
    }
    for (table, columns) in [
        ("CopyBuffers", &["lID", "lClipID", "lCopyBuffer"][..]),
        ("MainDeletes", &["clipID", "modifiedDate"][..]),
    ] {
        require_table(connection, table)?;
        for column in columns {
            require_column(connection, table, column)?;
        }
    }
    Ok(())
}

/// Applies the legacy additive schema upgrades in one transaction.
///
/// `now_unix_seconds` is used only when initializing newly added `lastPasteDate`
/// values that are not positive, keeping the migration deterministic in tests.
pub fn upgrade_schema(
    connection: &mut Connection,
    now_unix_seconds: i64,
) -> Result<(), DatabaseError> {
    validate_base_schema(connection)?;

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for table in ["Main", "Data", "Types"] {
        require_table(&transaction, table)?;
    }
    transaction.execute_batch(
        "CREATE TABLE IF NOT EXISTS CopyBuffers(
            lID INTEGER PRIMARY KEY AUTOINCREMENT,
            lClipID INTEGER,
            lCopyBuffer INTEGER
        );
        CREATE TABLE IF NOT EXISTS MainDeletes(
            clipID INTEGER,
            modifiedDate
        );",
    )?;

    let clip_order_added = add_column_if_missing(&transaction, "Main", "clipOrder", "REAL")?;
    let group_order_added = add_column_if_missing(&transaction, "Main", "clipGroupOrder", "REAL")?;
    if clip_order_added {
        transaction.execute("UPDATE Main SET clipOrder = lDate", [])?;
    }
    if group_order_added {
        transaction.execute("UPDATE Main SET clipGroupOrder = lDate", [])?;
    }
    if clip_order_added || group_order_added {
        transaction.execute_batch("DROP INDEX IF EXISTS Main_Date;")?;
    }

    add_column_if_missing(&transaction, "Main", "globalShortCut", "INTEGER")?;
    if add_column_if_missing(&transaction, "Main", "lastPasteDate", "INTEGER")? {
        transaction.execute("UPDATE Main SET lastPasteDate = lDate", [])?;
        transaction.execute(
            "UPDATE Main SET lastPasteDate = ?1 WHERE lastPasteDate <= 0",
            [now_unix_seconds],
        )?;
    }

    let sticky_order_added =
        add_column_if_missing(&transaction, "Main", "stickyClipOrder", "REAL")?;
    let sticky_group_order_added =
        add_column_if_missing(&transaction, "Main", "stickyClipGroupOrder", "REAL")?;
    if sticky_order_added || sticky_group_order_added {
        transaction.execute_batch(
            "UPDATE Main SET stickyClipOrder = -(2147483647)
                WHERE stickyClipOrder IS NULL OR stickyClipOrder = 0;
             UPDATE Main SET stickyClipGroupOrder = -(2147483647)
                WHERE stickyClipGroupOrder IS NULL OR stickyClipGroupOrder = 0;",
        )?;
    }

    add_column_if_missing(&transaction, "Main", "MoveToGroupShortCut", "INTEGER")?;
    add_column_if_missing(&transaction, "Main", "GlobalMoveToGroupShortCut", "INTEGER")?;

    transaction.execute_batch(
        "DROP TRIGGER IF EXISTS delete_data_trigger;
         DROP TRIGGER IF EXISTS delete_copy_buffer_trigger;
         DROP TRIGGER IF EXISTS MainDeletes_delete_data_trigger;
         CREATE TRIGGER delete_data_trigger BEFORE DELETE ON Main FOR EACH ROW
         BEGIN
             INSERT INTO MainDeletes VALUES(old.lID, datetime('now'));
         END;
         CREATE TRIGGER MainDeletes_delete_data_trigger BEFORE DELETE ON MainDeletes FOR EACH ROW
         BEGIN
             DELETE FROM CopyBuffers WHERE lClipID = old.clipID;
             DELETE FROM Data WHERE lParentID = old.clipID;
         END;
         CREATE INDEX IF NOT EXISTS Main_ID ON Main(lID ASC);
         CREATE INDEX IF NOT EXISTS Data_ID ON Data(lID ASC);
         CREATE INDEX IF NOT EXISTS Main_ClipOrder ON Main(clipOrder DESC);
         CREATE INDEX IF NOT EXISTS Main_ClipGroupOrder ON Main(clipGroupOrder DESC);
         CREATE INDEX IF NOT EXISTS Main_ParentId ON Main(lParentID DESC);
         CREATE INDEX IF NOT EXISTS Main_IsGroup ON Main(bIsGroup DESC);
         CREATE INDEX IF NOT EXISTS Data_ParentId_Format
             ON Data(lParentID COLLATE BINARY ASC, strClipBoardFormat COLLATE NOCASE ASC);
         DROP INDEX IF EXISTS Main_NoGroup;
         DROP INDEX IF EXISTS Main_InGroup;
         DROP INDEX IF EXISTS Main_ShortCut;
         CREATE INDEX IF NOT EXISTS Main_TopLevelParentID
             ON Main(lParentId ASC, stickyClipOrder DESC, bIsGroup ASC, clipOrder DESC);
         CREATE INDEX IF NOT EXISTS Main_TopLevel
             ON Main(stickyClipOrder DESC, bIsGroup ASC, clipOrder DESC);
         CREATE INDEX IF NOT EXISTS Main_InGroup2
             ON Main(lParentId ASC, stickyClipGroupOrder DESC, bIsGroup ASC, clipGroupOrder DESC);
         CREATE INDEX IF NOT EXISTS Main_ShortCut2
             ON Main(lShortCut DESC, globalShortCut DESC);
         CREATE INDEX IF NOT EXISTS Main_MoveToGroup
             ON Main(MoveToGroupShortCut DESC, GlobalMoveToGroupShortCut DESC);
         CREATE INDEX IF NOT EXISTS Main_CRC ON Main(CRC ASC);",
    )?;

    validate_current_schema(&transaction)?;
    transaction.commit()?;
    Ok(())
}

fn insert_payloads(
    connection: &Connection,
    clip_id: i64,
    payloads: &[ClipboardPayload],
) -> Result<(), DatabaseError> {
    let mut statement = connection.prepare(
        "INSERT INTO Data (lParentID, strClipBoardFormat, ooData)
         VALUES (?1, ?2, ?3)",
    )?;
    for payload in payloads.iter().rev() {
        statement.execute(params![
            clip_id,
            payload.format_name,
            payload.data.as_slice()
        ])?;
    }
    Ok(())
}

/// Inserts a clip and its exact clipboard payload bytes atomically.
pub fn insert_clip(
    connection: &mut Connection,
    clip: &NewClip<'_>,
    payloads: &[ClipboardPayload],
    duplicate_policy: DuplicatePolicy,
) -> Result<InsertOutcome, DatabaseError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let duplicate_id = if clip.parent_id < 0 {
        match duplicate_policy {
            DuplicatePolicy::Allow => None,
            DuplicatePolicy::RejectMatchingChecksum => transaction
                .query_row(
                    "SELECT lID FROM Main WHERE CRC = ?1",
                    [clip.checksum],
                    |row| row.get(0),
                )
                .optional()?,
            DuplicatePolicy::RejectBackToBack {
                previous_clip_id,
                previous_checksum,
            } if previous_checksum == clip.checksum => Some(previous_clip_id),
            DuplicatePolicy::RejectBackToBack { .. } => None,
        }
    } else {
        None
    };

    if let Some(id) = duplicate_id {
        transaction.execute(
            "UPDATE Main SET clipOrder = ?1 WHERE lID = ?2",
            params![clip.clip_order, id],
        )?;
        transaction.commit()?;
        return Ok(InsertOutcome::Duplicate(id));
    }

    transaction.execute(
        "INSERT INTO Main (
            lDate, mText, lShortCut, lDontAutoDelete, CRC, bIsGroup, lParentID,
            QuickPasteText, clipOrder, clipGroupOrder, globalShortCut, lastPasteDate,
            stickyClipOrder, stickyClipGroupOrder, MoveToGroupShortCut,
            GlobalMoveToGroupShortCut
         ) VALUES (
            ?1, ?2, ?3, ?4, ?5, 0, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15
         )",
        params![
            clip.date,
            clip.text,
            clip.shortcut,
            clip.dont_auto_delete,
            clip.checksum,
            clip.parent_id,
            clip.quick_paste_text,
            clip.clip_order,
            clip.clip_group_order,
            clip.global_shortcut,
            clip.last_paste_date,
            clip.sticky_clip_order,
            clip.sticky_clip_group_order,
            clip.move_to_group_shortcut,
            clip.global_move_to_group_shortcut,
        ],
    )?;
    let id = transaction.last_insert_rowid();
    insert_payloads(&transaction, id, payloads)?;
    transaction.commit()?;
    Ok(InsertOutcome::Inserted(id))
}

/// Creates a group row using the legacy non-sticky sentinel values.
pub fn create_group(
    connection: &mut Connection,
    date: i64,
    name: &str,
    parent_id: i64,
) -> Result<i64, DatabaseError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    transaction.execute(
        "INSERT INTO Main (
            lDate, mText, lDontAutoDelete, bIsGroup, lParentID,
            stickyClipOrder, stickyClipGroupOrder
         ) VALUES (?1, ?2, 0, 1, ?3, -(2147483647), -(2147483647))",
        params![date, name, parent_id],
    )?;
    let id = transaction.last_insert_rowid();
    transaction.commit()?;
    Ok(id)
}

/// Updates the metadata fields changed by the legacy clip editor.
pub fn update_clip(
    connection: &Connection,
    clip_id: i64,
    update: &ClipUpdate<'_>,
) -> Result<bool, DatabaseError> {
    let changed = connection.execute(
        "UPDATE Main SET
            lShortCut = ?1,
            mText = ?2,
            lParentID = ?3,
            lDontAutoDelete = ?4,
            QuickPasteText = ?5,
            clipOrder = ?6,
            clipGroupOrder = ?7,
            globalShortCut = ?8,
            stickyClipOrder = ?9,
            stickyClipGroupOrder = ?10,
            MoveToGroupShortCut = ?11,
            GlobalMoveToGroupShortCut = ?12
         WHERE lID = ?13",
        params![
            update.shortcut,
            update.text,
            update.parent_id,
            update.dont_auto_delete,
            update.quick_paste_text,
            update.clip_order,
            update.clip_group_order,
            update.global_shortcut,
            update.sticky_clip_order,
            update.sticky_clip_group_order,
            update.move_to_group_shortcut,
            update.global_move_to_group_shortcut,
            clip_id,
        ],
    )?;
    Ok(changed != 0)
}

/// Replaces a clip's formats and checksum atomically.
pub fn replace_clip_payloads(
    connection: &mut Connection,
    clip_id: i64,
    checksum: i64,
    payloads: &[ClipboardPayload],
) -> Result<(), DatabaseError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    transaction.execute("DELETE FROM Data WHERE lParentID = ?1", [clip_id])?;
    insert_payloads(&transaction, clip_id, payloads)?;
    if transaction.execute(
        "UPDATE Main SET CRC = ?1 WHERE lID = ?2",
        params![checksum, clip_id],
    )? == 0
    {
        return Err(DatabaseError::ClipNotFound(clip_id));
    }
    transaction.commit()?;
    Ok(())
}

/// Deletes the Main row; the legacy triggers retain its data until tombstone cleanup.
pub fn delete_clip(connection: &Connection, clip_id: i64) -> Result<bool, DatabaseError> {
    Ok(connection.execute("DELETE FROM Main WHERE lID = ?1", [clip_id])? != 0)
}

/// Returns the row counts displayed by the legacy database statistics panel.
pub fn database_counts(connection: &Connection) -> Result<DatabaseCounts, DatabaseError> {
    connection
        .query_row(
            "SELECT (SELECT COUNT(lID) FROM Main), (SELECT COUNT(lID) FROM Data)",
            [],
            |row| {
                Ok(DatabaseCounts {
                    main_rows: row.get(0)?,
                    format_rows: row.get(1)?,
                })
            },
        )
        .map_err(DatabaseError::from)
}

fn first_order(
    connection: &Connection,
    query: &str,
    parent_id: Option<i64>,
) -> Result<Option<Option<f64>>, DatabaseError> {
    match parent_id {
        Some(parent_id) => Ok(connection
            .query_row(query, [parent_id], |row| row.get(0))
            .optional()?),
        None => Ok(connection
            .query_row(query, [], |row| row.get(0))
            .optional()?),
    }
}

/// Computes the next insertion order using the legacy top-level/group scopes.
pub fn next_clip_order(connection: &Connection, parent_id: i64) -> Result<f64, DatabaseError> {
    let order = if parent_id < 0 {
        first_order(
            connection,
            "SELECT clipOrder FROM Main ORDER BY clipOrder DESC LIMIT 1",
            None,
        )?
    } else {
        first_order(
            connection,
            "SELECT clipGroupOrder FROM Main
             WHERE lParentID = ?1 ORDER BY clipGroupOrder DESC LIMIT 1",
            Some(parent_id),
        )?
    };
    Ok(order.map_or(0.0, |value| value.unwrap_or(0.0) + 1.0))
}

/// Computes the final insertion order using the legacy empty-list behavior.
pub fn last_clip_order(connection: &Connection, parent_id: i64) -> Result<f64, DatabaseError> {
    let order = if parent_id < 0 {
        first_order(
            connection,
            "SELECT clipOrder FROM Main
             WHERE clipOrder IS NOT NULL ORDER BY clipOrder ASC LIMIT 1",
            None,
        )?
    } else {
        first_order(
            connection,
            "SELECT clipGroupOrder FROM Main
             WHERE lParentID = ?1 AND clipGroupOrder IS NOT NULL
             ORDER BY clipGroupOrder ASC LIMIT 1",
            Some(parent_id),
        )?
    };
    Ok(order.map_or(0.0, |value| value.unwrap_or(0.0) - 1.0))
}

/// Computes the top sticky order in the legacy top-level/group scope.
pub fn next_sticky_order(connection: &Connection, parent_id: i64) -> Result<f64, DatabaseError> {
    let order = if parent_id < 0 {
        first_order(
            connection,
            "SELECT stickyClipOrder FROM Main
             WHERE stickyClipOrder <> -(2147483647)
             ORDER BY stickyClipOrder DESC LIMIT 1",
            None,
        )?
    } else {
        first_order(
            connection,
            "SELECT stickyClipGroupOrder FROM Main
             WHERE lParentID = ?1 AND stickyClipGroupOrder <> -(2147483647)
             ORDER BY stickyClipGroupOrder DESC LIMIT 1",
            Some(parent_id),
        )?
    };
    let next = order.map_or(1.0, |value| value.unwrap_or(0.0) + 1.0);
    Ok(if next == 0.0 { 1.0 } else { next })
}

/// Computes the last sticky order in the legacy top-level/group scope.
pub fn last_sticky_order(connection: &Connection, parent_id: i64) -> Result<f64, DatabaseError> {
    let order = if parent_id < 0 {
        first_order(
            connection,
            "SELECT stickyClipOrder FROM Main
             WHERE stickyClipOrder <> -(2147483647)
             ORDER BY stickyClipOrder ASC LIMIT 1",
            None,
        )?
    } else {
        first_order(
            connection,
            "SELECT stickyClipGroupOrder FROM Main
             WHERE lParentID = ?1 AND stickyClipGroupOrder <> -(2147483647)
             ORDER BY stickyClipGroupOrder ASC LIMIT 1",
            Some(parent_id),
        )?
    };
    let last = order.map_or(1.0, |value| value.unwrap_or(0.0) - 1.0);
    Ok(if last == 0.0 { -1.0 } else { last })
}

struct TemporaryFile {
    path: PathBuf,
}

impl Drop for TemporaryFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn reserve_temporary_file(
    parent: &Path,
    label: &str,
) -> Result<(TemporaryFile, File), DatabaseError> {
    for _ in 0..128 {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| io::Error::other(error.to_string()))?
            .as_nanos();
        let sequence = TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = parent.join(format!(
            ".ditto-{label}-{}-{timestamp}-{sequence}.tmp",
            std::process::id()
        ));
        match OpenOptions::new()
            .write(true)
            .read(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => return Ok((TemporaryFile { path }, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "temporary filename collision limit reached",
    )
    .into())
}

fn destination_parent(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

fn publish_without_replacing(
    temporary: &TemporaryFile,
    destination: &Path,
) -> Result<(), DatabaseError> {
    fs::hard_link(&temporary.path, destination)?;
    fs::remove_file(&temporary.path)?;
    Ok(())
}

/// Opens an existing database without creating a missing file.
pub fn open_database(
    path: &Path,
    mode: DatabaseOpenMode,
    busy_timeout: Duration,
) -> Result<Connection, DatabaseError> {
    if mode == DatabaseOpenMode::ReadWrite
        && fs::metadata(path)
            .map(|metadata| metadata.permissions().readonly())
            .unwrap_or(false)
    {
        return Err(DatabaseError::InvalidDatabase(
            "database file is read-only".to_owned(),
        ));
    }

    let flags = match mode {
        DatabaseOpenMode::ReadOnly => OpenFlags::SQLITE_OPEN_READ_ONLY,
        DatabaseOpenMode::ReadWrite => OpenFlags::SQLITE_OPEN_READ_WRITE,
    };
    let connection = Connection::open_with_flags(path, flags)?;
    connection.busy_timeout(busy_timeout)?;
    Ok(connection)
}

/// Classifies Windows-style database roots independently of the host OS.
pub fn classify_database_path(path: &str) -> DatabasePathRoot {
    let normalized = path.replace('/', "\\");
    let lower = normalized.to_ascii_lowercase();
    if lower.starts_with("\\\\?\\unc\\") {
        return DatabasePathRoot::NetworkShare;
    }

    let drive_path = if lower.starts_with("\\\\?\\") {
        &normalized[4..]
    } else {
        normalized.as_str()
    };
    let mut chars = drive_path.chars();
    if let (Some(letter), Some(':')) = (chars.next(), chars.next()) {
        if letter.is_ascii_alphabetic() {
            return DatabasePathRoot::Drive(letter.to_ascii_uppercase());
        }
    }
    if normalized.starts_with("\\\\") && !lower.starts_with("\\\\?\\") {
        return DatabasePathRoot::NetworkShare;
    }
    DatabasePathRoot::Other
}

/// Mirrors the legacy rule that waits for UNC and non-C drive locations.
pub fn should_defer_missing_database_creation(path: &str) -> bool {
    match classify_database_path(path) {
        DatabasePathRoot::NetworkShare => true,
        DatabasePathRoot::Drive(letter) => letter != 'C',
        DatabasePathRoot::Other => false,
    }
}

/// Chooses the legacy default database filename, preserving existing candidates.
pub fn default_database_path(directory: &Path, mut exists: impl FnMut(&Path) -> bool) -> PathBuf {
    let first = directory.join("Ditto.db");
    if !exists(&first) {
        return first;
    }
    let mut suffix = 1_u64;
    loop {
        let candidate = directory.join(format!("Ditto_{suffix}.db"));
        if !exists(&candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

/// Checks for the extensionless `portable` marker beside the executable.
pub fn portable_marker_exists(executable_directory: &Path) -> bool {
    executable_directory.join("portable").exists()
}

fn create_database_file(path: &Path) -> Result<(), DatabaseError> {
    let (temporary, file) = reserve_temporary_file(destination_parent(path), "database")?;
    drop(file);
    let mut connection = Connection::open(&temporary.path)?;
    create_schema(&mut connection)?;
    drop(connection);
    publish_without_replacing(&temporary, path)
}

/// Opens an existing file, defers unavailable remote drives, or creates a new DB.
///
/// If creation at the preferred local path fails without creating that path, the
/// default path is attempted and returned. The default's parent directory is
/// created as in the legacy startup flow.
pub fn ensure_database(
    preferred: &Path,
    default_path: &Path,
) -> Result<EnsureDatabaseOutcome, DatabaseError> {
    if preferred.exists() {
        return Ok(EnsureDatabaseOutcome::Existing(preferred.to_path_buf()));
    }
    if should_defer_missing_database_creation(&preferred.to_string_lossy()) {
        return Ok(EnsureDatabaseOutcome::Deferred(preferred.to_path_buf()));
    }

    match create_database_file(preferred) {
        Ok(()) => Ok(EnsureDatabaseOutcome::Created(preferred.to_path_buf())),
        Err(preferred_error) if preferred.exists() => Err(preferred_error),
        Err(preferred_error) => {
            fs::create_dir_all(destination_parent(default_path))?;
            match create_database_file(default_path) {
                Ok(()) => Ok(EnsureDatabaseOutcome::Created(default_path.to_path_buf())),
                Err(fallback_error) => Err(DatabaseError::FallbackCreationFailed {
                    preferred: preferred_error.to_string(),
                    fallback: fallback_error.to_string(),
                }),
            }
        }
    }
}

/// Renames an unrecognized database to its legacy `_BAD.` filename safely.
pub fn preserve_unrecognized_database(path: &Path) -> Result<PathBuf, DatabaseError> {
    let filename = path
        .file_name()
        .and_then(|filename| filename.to_str())
        .ok_or_else(|| {
            DatabaseError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                "database filename is not valid UTF-8",
            ))
        })?;
    let destination = path.with_file_name(filename.replace('.', "_BAD."));
    fs::hard_link(path, &destination)?;
    fs::remove_file(path)?;
    Ok(destination)
}

/// Exports a Ditto database into the legacy version-1 `.dto` SQLite schema.
///
/// Payload blobs are stored with zlib compression and `lOriginalSize` retains
/// the exact uncompressed byte length required by the legacy importer.
pub fn export_dto_v1(source: &Connection, destination: &Path) -> Result<(), DatabaseError> {
    if destination.exists() {
        return Err(DatabaseError::InvalidDatabase(
            "DTO destination already exists".to_owned(),
        ));
    }

    let mut destination = Connection::open(destination)?;
    let transaction =
        destination.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    transaction.execute_batch(
        "CREATE TABLE Main (lID INTEGER PRIMARY KEY, lVersion INTEGER, mText TEXT);
         CREATE TABLE Data (lID INTEGER PRIMARY KEY, lParentID INTEGER, strClipBoardFormat TEXT, lOriginalSize INTEGER, ooData BLOB);",
    )?;

    let mut main = source.prepare("SELECT lID, mText FROM Main")?;
    let mut rows = main.query([])?;
    while let Some(row) = rows.next()? {
        let main_id: i64 = row.get(0)?;
        let description: String = row.get(1)?;
        transaction.execute(
            "INSERT INTO Main (lID, lVersion, mText) VALUES (?1, 1, ?2)",
            params![main_id, description],
        )?;

        let mut data = source.prepare(
            "SELECT strClipBoardFormat, ooData FROM Data WHERE lParentID = ?1 ORDER BY lID DESC",
        )?;
        let mut data_rows = data.query(params![main_id])?;
        while let Some(data_row) = data_rows.next()? {
            let format_name: String = data_row.get(0)?;
            let plain: Vec<u8> = data_row.get(1)?;
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(&plain)?;
            let compressed = encoder.finish()?;
            let original_size = i64::try_from(plain.len()).map_err(|_| {
                DatabaseError::InvalidDatabase(
                    "DTO payload is too large for SQLite integer size".to_owned(),
                )
            })?;
            transaction.execute(
                "INSERT INTO Data (lParentID, strClipBoardFormat, lOriginalSize, ooData) VALUES (?1, ?2, ?3, ?4)",
                params![main_id, format_name, original_size, compressed],
            )?;
        }
    }
    transaction.commit()?;
    Ok(())
}

/// Imports version-1 `.dto` rows without adding them to a live database or
/// accessing the Windows clipboard.
pub fn import_dto_v1(dto: &Path) -> Result<Vec<DtoV1>, DatabaseError> {
    let connection = Connection::open(dto)?;
    let mut main = connection
        .prepare("SELECT lID, lVersion, mText FROM Main WHERE lVersion = 1 ORDER BY lID DESC")?;
    let mut rows = main.query([])?;
    let mut result = Vec::new();
    while let Some(row) = rows.next()? {
        let main_id: i64 = row.get(0)?;
        let description: String = row.get(2)?;
        let mut data = connection.prepare(
            "SELECT strClipBoardFormat, lOriginalSize, ooData FROM Data WHERE lParentID = ?1 ORDER BY lID DESC",
        )?;
        let mut data_rows = data.query(params![main_id])?;
        let mut formats = Vec::new();
        while let Some(data_row) = data_rows.next()? {
            let format_name: String = data_row.get(0)?;
            let original_size: i64 = data_row.get(1)?;
            let compressed: Vec<u8> = data_row.get(2)?;
            let original_size = usize::try_from(original_size).map_err(|_| {
                DatabaseError::InvalidDatabase("DTO payload original size is negative".to_owned())
            })?;
            let mut decoder = ZlibDecoder::new(compressed.as_slice());
            let mut plain = Vec::new();
            decoder.read_to_end(&mut plain).map_err(|error| {
                DatabaseError::InvalidDatabase(format!("DTO payload decompression failed: {error}"))
            })?;
            if plain.len() != original_size {
                return Err(DatabaseError::InvalidDatabase(
                    "DTO payload size differs from lOriginalSize".to_owned(),
                ));
            }
            formats.push(DtoFormatPayload {
                format_name,
                original_size,
                zlib_data: compressed,
            });
        }
        result.push(DtoV1 {
            description,
            formats,
        });
    }
    Ok(result)
}

/// Gzip-compresses a database file to a new destination without replacing files.
pub fn backup_database(source: &Path, destination: &Path) -> Result<(), DatabaseError> {
    let (temporary, file) = reserve_temporary_file(destination_parent(destination), "backup")?;
    let mut encoder = GzEncoder::new(file, Compression::default());
    let mut source_file = File::open(source)?;
    copy(&mut source_file, &mut encoder)?;
    encoder.finish()?.sync_all()?;
    publish_without_replacing(&temporary, destination)
}

/// Decompresses, validates, upgrades, and atomically publishes a database backup.
///
/// The destination must not already exist. Failed decompression, validation, or
/// migration leaves the backup and any pre-existing destination untouched.
pub fn restore_database(
    backup: &Path,
    destination: &Path,
    now_unix_seconds: i64,
) -> Result<(), DatabaseError> {
    let (temporary, mut output) =
        reserve_temporary_file(destination_parent(destination), "restore")?;
    let mut decoder = GzDecoder::new(File::open(backup)?);
    copy(&mut decoder, &mut output)?;
    output.sync_all()?;
    drop(output);

    let mut connection = Connection::open(&temporary.path)?;
    let integrity: String = connection.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
    if integrity != "ok" {
        return Err(DatabaseError::InvalidDatabase(integrity));
    }
    upgrade_schema(&mut connection, now_unix_seconds)?;
    drop(connection);
    publish_without_replacing(&temporary, destination)
}

#[cfg(test)]
mod tests {
    use super::{
        backup_database, classify_database_path, column_exists, create_group, create_schema,
        database_counts, default_database_path, delete_clip, ensure_database, export_dto_v1,
        import_dto_v1, insert_clip, last_clip_order, last_sticky_order, next_clip_order,
        next_sticky_order, open_database, portable_marker_exists, preserve_unrecognized_database,
        replace_clip_payloads, restore_database, should_defer_missing_database_creation,
        table_exists, update_clip, upgrade_schema, validate_current_schema, ClipUpdate,
        DatabaseCounts, DatabaseError, DatabaseOpenMode, DatabasePathRoot, DuplicatePolicy,
        EnsureDatabaseOutcome, InsertOutcome, NewClip,
    };
    use ditto_data_formats::ClipboardPayload;
    use ditto_legacy_oracle::execute_fixture;
    use rusqlite::Connection;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::Duration;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn schema_objects(connection: &Connection) -> Vec<(String, String)> {
        let mut statement = connection
            .prepare(
                "SELECT type, name FROM sqlite_schema
                 WHERE name NOT LIKE 'sqlite_%'
                 ORDER BY type, name",
            )
            .expect("prepare schema object query");
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .expect("query schema objects")
            .collect::<rusqlite::Result<Vec<_>>>()
            .expect("read schema objects")
    }

    fn table_columns(connection: &Connection, table: &str) -> Vec<String> {
        let mut statement = connection
            .prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")
            .expect("prepare table column query");
        statement
            .query_map([table], |row| row.get(0))
            .expect("query table columns")
            .collect::<rusqlite::Result<Vec<_>>>()
            .expect("read table columns")
    }

    fn sample_clip(checksum: i64, parent_id: i64, clip_order: f64) -> NewClip<'static> {
        NewClip {
            date: 1_700_000_000,
            text: "clip's text",
            shortcut: 0,
            dont_auto_delete: false,
            checksum,
            parent_id,
            quick_paste_text: "quick",
            clip_order,
            clip_group_order: 0.0,
            global_shortcut: false,
            last_paste_date: 1_700_000_000,
            sticky_clip_order: -2_147_483_647.0,
            sticky_clip_group_order: -2_147_483_647.0,
            move_to_group_shortcut: 0,
            global_move_to_group_shortcut: false,
        }
    }

    struct TemporaryDatabase(PathBuf);

    impl TemporaryDatabase {
        fn new() -> Self {
            let unique_id = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock is before Unix epoch")
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "ditto-database-{}-{unique_id}.db",
                std::process::id()
            ));
            Self(path)
        }
    }

    impl Drop for TemporaryDatabase {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[test]
    fn creates_current_schema_and_delete_cleanup_triggers() {
        let mut connection = Connection::open_in_memory().expect("open in-memory database");
        create_schema(&mut connection).expect("create Ditto schema");
        validate_current_schema(&connection).expect("validate Ditto schema");

        connection
            .execute("INSERT INTO Main (lDate, mText) VALUES (1, 'sample')", [])
            .expect("insert clip");
        connection
            .execute(
                "INSERT INTO Data (lParentID, strClipBoardFormat, ooData)
                 VALUES (1, 'CF_UNICODETEXT', X'41000000')",
                [],
            )
            .expect("insert clipboard format");
        connection
            .execute(
                "INSERT INTO CopyBuffers (lClipID, lCopyBuffer) VALUES (1, 2)",
                [],
            )
            .expect("insert copy buffer");
        connection
            .execute("DELETE FROM Main WHERE lID = 1", [])
            .expect("delete clip");

        let tombstones: i64 = connection
            .query_row("SELECT COUNT(*) FROM MainDeletes", [], |row| row.get(0))
            .expect("count deletion tombstones");
        assert_eq!(tombstones, 1);
        connection
            .execute("DELETE FROM MainDeletes WHERE clipID = 1", [])
            .expect("delete tombstone");
        let remaining_payloads: i64 = connection
            .query_row("SELECT COUNT(*) FROM Data", [], |row| row.get(0))
            .expect("count format payloads");
        let remaining_buffers: i64 = connection
            .query_row("SELECT COUNT(*) FROM CopyBuffers", [], |row| row.get(0))
            .expect("count copy buffers");
        assert_eq!(remaining_payloads, 0);
        assert_eq!(remaining_buffers, 0);
    }

    #[test]
    fn refuses_to_create_schema_over_existing_objects() {
        let mut connection = Connection::open_in_memory().expect("open in-memory database");
        connection
            .execute("CREATE TABLE preserved (value TEXT)", [])
            .expect("create existing table");
        connection
            .execute("INSERT INTO preserved VALUES ('keep')", [])
            .expect("insert existing row");

        assert!(matches!(
            create_schema(&mut connection),
            Err(DatabaseError::NonEmptyDatabase)
        ));
        let preserved: String = connection
            .query_row("SELECT value FROM preserved", [], |row| row.get(0))
            .expect("read preserved row");
        assert_eq!(preserved, "keep");
    }

    #[test]
    fn opens_database_created_by_legacy_sqlite_oracle() {
        let database = TemporaryDatabase::new();
        execute_fixture(
            &database.0,
            include_str!("../../legacy-oracle/fixtures/database.sql"),
        )
        .expect("create database with legacy SQLite");

        let connection = Connection::open(&database.0).expect("open legacy database with Rust");
        validate_current_schema(&connection).expect("validate legacy schema");
        let mut rust_schema = Connection::open_in_memory().expect("open Rust schema database");
        create_schema(&mut rust_schema).expect("create Rust schema");
        assert_eq!(schema_objects(&connection), schema_objects(&rust_schema));
        for table in ["CopyBuffers", "Data", "Main", "MainDeletes", "Types"] {
            assert_eq!(
                table_columns(&connection, table),
                table_columns(&rust_schema, table),
                "column contract differs for {table}"
            );
        }
        let text: String = connection
            .query_row("SELECT mText FROM Main WHERE lID = 1", [], |row| row.get(0))
            .expect("read legacy clip");
        assert_eq!(text, "Sanitized sample");
        let payload: Vec<u8> = connection
            .query_row("SELECT ooData FROM Data WHERE lID = 1", [], |row| {
                row.get(0)
            })
            .expect("read legacy clipboard bytes");
        assert_eq!(payload, b"S\0a\0m\0p\0l\0e\0\0\0");
    }

    #[test]
    fn upgrades_legacy_schema_without_losing_clip_or_payload_data() {
        let database = TemporaryDatabase::new();
        execute_fixture(
            &database.0,
            include_str!("../../legacy-oracle/fixtures/database-legacy.sql"),
        )
        .expect("create legacy database with SQLite oracle");
        let mut connection = Connection::open(&database.0).expect("open legacy database with Rust");

        upgrade_schema(&mut connection, 1_800_000_000).expect("upgrade legacy schema");
        validate_current_schema(&connection).expect("validate upgraded schema");

        let order: (f64, f64, i64) = connection
            .query_row(
                "SELECT clipOrder, clipGroupOrder, lastPasteDate
                 FROM Main WHERE lID = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("read migrated legacy values");
        assert_eq!(order, (1_700_000_000.0, 1_700_000_000.0, 1_700_000_000));
        let zero_date_last_paste: i64 = connection
            .query_row("SELECT lastPasteDate FROM Main WHERE lID = 2", [], |row| {
                row.get(0)
            })
            .expect("read initialized last paste date");
        assert_eq!(zero_date_last_paste, 1_800_000_000);
        let payload: Vec<u8> = connection
            .query_row("SELECT ooData FROM Data WHERE lID = 1", [], |row| {
                row.get(0)
            })
            .expect("read preserved format payload");
        assert_eq!(payload, b"S\0a\0m\0p\0l\0e\0\0\0");

        let mut current = Connection::open_in_memory().expect("open current schema database");
        create_schema(&mut current).expect("create current schema");
        assert_eq!(schema_objects(&connection), schema_objects(&current));
        for table in ["CopyBuffers", "Data", "Main", "MainDeletes", "Types"] {
            assert_eq!(
                table_columns(&connection, table),
                table_columns(&current, table)
            );
        }
    }

    #[test]
    fn rolls_back_partial_schema_upgrade_on_failure() {
        let mut connection = Connection::open_in_memory().expect("open in-memory database");
        connection
            .execute_batch(
                "CREATE TABLE Main(
                    lID INTEGER PRIMARY KEY AUTOINCREMENT,
                    lDate INTEGER,
                    mText TEXT,
                    lShortCut INTEGER,
                    lDontAutoDelete INTEGER,
                    CRC INTEGER,
                    bIsGroup INTEGER,
                    lParentID INTEGER,
                    QuickPasteText TEXT
                );
                CREATE TABLE Data(
                    lID INTEGER PRIMARY KEY AUTOINCREMENT,
                    lParentID INTEGER,
                    strClipBoardFormat TEXT,
                    ooData BLOB
                );
                CREATE TABLE Types(
                    lID INTEGER PRIMARY KEY AUTOINCREMENT,
                    TypeText TEXT
                );
                INSERT INTO Main (lDate, mText) VALUES (10, 'preserved');
                CREATE TRIGGER reject_updates BEFORE UPDATE ON Main
                BEGIN
                    SELECT RAISE(ABORT, 'injected upgrade failure');
                END;",
            )
            .expect("create legacy schema with failing update trigger");

        assert!(upgrade_schema(&mut connection, 1_800_000_000).is_err());
        assert!(!column_exists(&connection, "Main", "clipOrder").expect("inspect Main"));
        assert!(!table_exists(&connection, "MainDeletes").expect("inspect MainDeletes"));
        let text: String = connection
            .query_row("SELECT mText FROM Main WHERE lID = 1", [], |row| row.get(0))
            .expect("read preserved clip");
        assert_eq!(text, "preserved");
    }

    #[test]
    fn inserts_clips_payloads_and_applies_duplicate_policies() {
        let mut connection = Connection::open_in_memory().expect("open in-memory database");
        create_schema(&mut connection).expect("create Ditto schema");
        let payloads = [
            ClipboardPayload {
                format_name: "FORMAT_A".to_owned(),
                data: vec![0, 1, 2],
            },
            ClipboardPayload {
                format_name: "FORMAT_B".to_owned(),
                data: vec![255, 0],
            },
        ];
        let clip = sample_clip(123, -1, 5.0);

        assert_eq!(
            insert_clip(&mut connection, &clip, &payloads, DuplicatePolicy::Allow)
                .expect("insert clip"),
            InsertOutcome::Inserted(1)
        );
        let formats: Vec<String> = {
            let mut statement = connection
                .prepare("SELECT strClipBoardFormat FROM Data ORDER BY lID DESC")
                .expect("prepare format query");
            statement
                .query_map([], |row| row.get(0))
                .expect("query formats")
                .collect::<rusqlite::Result<Vec<_>>>()
                .expect("read formats")
        };
        assert_eq!(formats, ["FORMAT_A", "FORMAT_B"]);

        assert_eq!(
            insert_clip(
                &mut connection,
                &sample_clip(123, -1, 9.0),
                &payloads,
                DuplicatePolicy::RejectMatchingChecksum,
            )
            .expect("reject duplicate by checksum"),
            InsertOutcome::Duplicate(1)
        );
        assert_eq!(
            insert_clip(
                &mut connection,
                &sample_clip(123, -1, 10.0),
                &payloads,
                DuplicatePolicy::RejectBackToBack {
                    previous_clip_id: 1,
                    previous_checksum: 123,
                },
            )
            .expect("reject back-to-back duplicate"),
            InsertOutcome::Duplicate(1)
        );
        assert_eq!(
            insert_clip(
                &mut connection,
                &sample_clip(123, 7, 11.0),
                &payloads,
                DuplicatePolicy::RejectMatchingChecksum,
            )
            .expect("groups do not use top-level duplicate checks"),
            InsertOutcome::Inserted(2)
        );
        let clip_count: i64 = connection
            .query_row("SELECT COUNT(*) FROM Main", [], |row| row.get(0))
            .expect("count clips");
        assert_eq!(clip_count, 2);
    }

    #[test]
    fn updates_replaces_and_deletes_clip_data_with_legacy_cleanup_semantics() {
        let mut connection = Connection::open_in_memory().expect("open in-memory database");
        create_schema(&mut connection).expect("create Ditto schema");
        let initial_payloads = [ClipboardPayload {
            format_name: "FORMAT_A".to_owned(),
            data: vec![1, 2, 3],
        }];
        insert_clip(
            &mut connection,
            &sample_clip(123, -1, 1.0),
            &initial_payloads,
            DuplicatePolicy::Allow,
        )
        .expect("insert clip");

        assert!(update_clip(
            &connection,
            1,
            &ClipUpdate {
                text: "updated's title",
                shortcut: 4,
                dont_auto_delete: true,
                parent_id: 8,
                quick_paste_text: "quick's text",
                clip_order: 2.0,
                clip_group_order: 3.0,
                global_shortcut: true,
                sticky_clip_order: 4.0,
                sticky_clip_group_order: 5.0,
                move_to_group_shortcut: 6,
                global_move_to_group_shortcut: true,
            }
        )
        .expect("update clip metadata"));
        let updated_text: String = connection
            .query_row("SELECT mText FROM Main WHERE lID = 1", [], |row| row.get(0))
            .expect("read updated clip title");
        assert_eq!(updated_text, "updated's title");

        let replacement = [ClipboardPayload {
            format_name: "FORMAT_C".to_owned(),
            data: vec![9, 0, 8],
        }];
        replace_clip_payloads(&mut connection, 1, 456, &replacement)
            .expect("replace clip payloads");
        let (checksum, format_name, data): (i64, String, Vec<u8>) = connection
            .query_row(
                "SELECT Main.CRC, Data.strClipBoardFormat, Data.ooData
                 FROM Main JOIN Data ON Data.lParentID = Main.lID
                 WHERE Main.lID = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("read replaced clip data");
        assert_eq!(checksum, 456);
        assert_eq!(format_name, "FORMAT_C");
        assert_eq!(data, [9, 0, 8]);
        assert!(matches!(
            replace_clip_payloads(&mut connection, 999, 789, &replacement),
            Err(DatabaseError::ClipNotFound(999))
        ));

        assert!(delete_clip(&connection, 1).expect("delete clip"));
        let pending_payloads: i64 = connection
            .query_row("SELECT COUNT(*) FROM Data", [], |row| row.get(0))
            .expect("count retained payloads");
        let tombstones: i64 = connection
            .query_row("SELECT COUNT(*) FROM MainDeletes", [], |row| row.get(0))
            .expect("count tombstones");
        assert_eq!(pending_payloads, 1);
        assert_eq!(tombstones, 1);
        connection
            .execute("DELETE FROM MainDeletes WHERE clipID = 1", [])
            .expect("clean tombstone");
        let remaining_payloads: i64 = connection
            .query_row("SELECT COUNT(*) FROM Data", [], |row| row.get(0))
            .expect("count cleaned payloads");
        assert_eq!(remaining_payloads, 0);
    }

    #[test]
    fn group_creation_and_clip_insertion_are_atomic() {
        let mut connection = Connection::open_in_memory().expect("open in-memory database");
        create_schema(&mut connection).expect("create Ditto schema");
        let group_id =
            create_group(&mut connection, 1_700_000_000, "group's name", -1).expect("create group");
        let (name, is_group, sticky_order): (String, i64, f64) = connection
            .query_row(
                "SELECT mText, bIsGroup, stickyClipOrder FROM Main WHERE lID = ?1",
                [group_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("read created group");
        assert_eq!(name, "group's name");
        assert_eq!(is_group, 1);
        assert_eq!(sticky_order, -2_147_483_647.0);

        connection
            .execute_batch(
                "CREATE TRIGGER reject_payload BEFORE INSERT ON Data
                 BEGIN
                     SELECT RAISE(ABORT, 'injected payload failure');
                 END;",
            )
            .expect("install failing payload trigger");
        let payload = [ClipboardPayload {
            format_name: "FORMAT_A".to_owned(),
            data: vec![1],
        }];
        assert!(insert_clip(
            &mut connection,
            &sample_clip(321, -1, 1.0),
            &payload,
            DuplicatePolicy::Allow,
        )
        .is_err());
        let clips: i64 = connection
            .query_row("SELECT COUNT(*) FROM Main WHERE bIsGroup = 0", [], |row| {
                row.get(0)
            })
            .expect("count clips after failed insert");
        assert_eq!(clips, 0);
    }

    #[test]
    fn statistics_and_ordering_match_legacy_query_scopes() {
        let mut connection = Connection::open_in_memory().expect("open in-memory database");
        create_schema(&mut connection).expect("create Ditto schema");
        assert_eq!(
            database_counts(&connection).expect("read empty stats"),
            DatabaseCounts::default()
        );
        assert_eq!(
            next_clip_order(&connection, -1).expect("next top-level order"),
            0.0
        );
        assert_eq!(
            last_clip_order(&connection, -1).expect("last top-level order"),
            0.0
        );
        assert_eq!(
            next_sticky_order(&connection, -1).expect("next sticky order"),
            1.0
        );
        assert_eq!(
            last_sticky_order(&connection, -1).expect("last sticky order"),
            1.0
        );

        connection
            .execute_batch(
                "INSERT INTO Main (lDate, mText, bIsGroup, lParentID, clipOrder,
                    clipGroupOrder, stickyClipOrder, stickyClipGroupOrder)
                 VALUES
                    (1, 'top-a', 0, -1, 10, 2, 5, 1),
                    (2, 'top-b', 0, -1, 20, 4, 2, -(2147483647)),
                    (3, 'group-a', 1, -1, 30, 0, -(2147483647), -(2147483647)),
                    (4, 'nested-a', 0, 99, 100, 8, 6, 3),
                    (5, 'nested-b', 0, 99, 40, 4, -(2147483647), 1);
                 INSERT INTO Data (lParentID, strClipBoardFormat, ooData)
                 VALUES (1, 'FORMAT_A', X'01'), (1, 'FORMAT_B', X'0203');",
            )
            .expect("insert ordering fixture rows");

        assert_eq!(
            database_counts(&connection).expect("read populated stats"),
            DatabaseCounts {
                main_rows: 5,
                format_rows: 2,
            }
        );
        assert_eq!(
            next_clip_order(&connection, -1).expect("next global order"),
            101.0
        );
        assert_eq!(
            next_clip_order(&connection, 99).expect("next group order"),
            9.0
        );
        assert_eq!(
            last_clip_order(&connection, -1).expect("last global order"),
            9.0
        );
        assert_eq!(
            last_clip_order(&connection, 99).expect("last group order"),
            3.0
        );
        assert_eq!(
            next_sticky_order(&connection, -1).expect("next global sticky"),
            7.0
        );
        assert_eq!(
            next_sticky_order(&connection, 99).expect("next group sticky"),
            4.0
        );
        assert_eq!(
            last_sticky_order(&connection, -1).expect("last global sticky"),
            1.0
        );
        assert_eq!(
            last_sticky_order(&connection, 99).expect("last group sticky"),
            -1.0
        );
    }

    #[test]
    fn gzip_backup_restores_database_and_preserves_binary_payloads() {
        let source = TemporaryDatabase::new();
        let backup = TemporaryDatabase::new();
        let restored = TemporaryDatabase::new();
        {
            let mut connection = Connection::open(&source.0).expect("open source database file");
            create_schema(&mut connection).expect("create source schema");
            connection
                .execute(
                    "INSERT INTO Main (lDate, mText, CRC, bIsGroup)
                     VALUES (10, 'backup clip', 7, 0)",
                    [],
                )
                .expect("insert source clip");
            connection
                .execute(
                    "INSERT INTO Data (lParentID, strClipBoardFormat, ooData)
                     VALUES (1, 'CUSTOM', X'00FF4100')",
                    [],
                )
                .expect("insert source payload");
        }

        backup_database(&source.0, &backup.0).expect("create gzip backup");
        let compressed = fs::read(&backup.0).expect("read compressed backup");
        assert_eq!(&compressed[..2], &[0x1f, 0x8b]);
        restore_database(&backup.0, &restored.0, 1_800_000_000).expect("restore gzip backup");

        let connection = Connection::open(&restored.0).expect("open restored database");
        validate_current_schema(&connection).expect("validate restored schema");
        let (text, payload): (String, Vec<u8>) = connection
            .query_row(
                "SELECT Main.mText, Data.ooData
                 FROM Main JOIN Data ON Data.lParentID = Main.lID
                 WHERE Main.lID = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("read restored content");
        assert_eq!(text, "backup clip");
        assert_eq!(payload, [0x00, 0xff, 0x41, 0x00]);
    }

    #[test]
    fn failed_restore_preserves_existing_destination_and_rejects_truncation() {
        let source = TemporaryDatabase::new();
        let backup = TemporaryDatabase::new();
        let truncated = TemporaryDatabase::new();
        let rejected_destination = TemporaryDatabase::new();
        {
            let mut connection = Connection::open(&source.0).expect("open source database file");
            create_schema(&mut connection).expect("create source schema");
        }
        backup_database(&source.0, &backup.0).expect("create gzip backup");

        let bytes = fs::read(&backup.0).expect("read compressed backup");
        fs::write(&truncated.0, &bytes[..bytes.len() - 8]).expect("write truncated backup");
        assert!(restore_database(&truncated.0, &rejected_destination.0, 1).is_err());
        assert!(!rejected_destination.0.exists());

        fs::write(&rejected_destination.0, b"preserve existing file")
            .expect("create existing destination");
        assert!(restore_database(&backup.0, &rejected_destination.0, 1).is_err());
        assert_eq!(
            fs::read(&rejected_destination.0).expect("read existing destination"),
            b"preserve existing file"
        );
    }

    #[test]
    fn location_policy_matches_legacy_roots_and_default_names() {
        assert_eq!(
            classify_database_path(r"\\server\share\Ditto.db"),
            DatabasePathRoot::NetworkShare
        );
        assert_eq!(
            classify_database_path(r"\\?\UNC\server\share\Ditto.db"),
            DatabasePathRoot::NetworkShare
        );
        assert_eq!(
            classify_database_path(r"\\?\C:\Ditto\Ditto.db"),
            DatabasePathRoot::Drive('C')
        );
        assert_eq!(
            classify_database_path(r"D:\Ditto\Ditto.db"),
            DatabasePathRoot::Drive('D')
        );
        assert!(should_defer_missing_database_creation(
            r"\\server\share\Ditto.db"
        ));
        assert!(should_defer_missing_database_creation(r"D:\Ditto\Ditto.db"));
        assert!(!should_defer_missing_database_creation(
            r"C:\Ditto\Ditto.db"
        ));
        assert!(!should_defer_missing_database_creation("/var/lib/ditto.db"));

        let default_path = default_database_path(Path::new(r"C:\Users\Alice\AppData"), |path| {
            matches!(
                path.file_name().and_then(|name| name.to_str()),
                Some("Ditto.db" | "Ditto_1.db")
            )
        });
        assert_eq!(
            default_path,
            Path::new(r"C:\Users\Alice\AppData").join("Ditto_2.db")
        );
    }

    #[test]
    fn portable_marker_and_existing_database_access_are_explicit() {
        let directory = TemporaryDatabase::new();
        fs::create_dir(&directory.0).expect("create executable directory");
        let marker = directory.0.join("portable");
        assert!(!portable_marker_exists(&directory.0));
        fs::write(&marker, []).expect("create portable marker");
        assert!(portable_marker_exists(&directory.0));
        fs::remove_file(&marker).expect("remove portable marker");
        fs::remove_dir(&directory.0).expect("remove executable directory");

        let database = TemporaryDatabase::new();
        {
            let mut connection = Connection::open(&database.0).expect("open database for setup");
            create_schema(&mut connection).expect("create database schema");
            connection
                .execute(
                    "INSERT INTO Main (lDate, mText) VALUES (1, 'read-only clip')",
                    [],
                )
                .expect("insert setup clip");
        }
        let read_only = open_database(
            &database.0,
            DatabaseOpenMode::ReadOnly,
            Duration::from_secs(1),
        )
        .expect("open existing database read-only");
        let count: i64 = read_only
            .query_row("SELECT COUNT(*) FROM Main", [], |row| row.get(0))
            .expect("read from read-only connection");
        assert_eq!(count, 1);
        assert!(read_only
            .execute("INSERT INTO Main (lDate, mText) VALUES (2, 'blocked')", [])
            .is_err());

        let missing = database.0.with_extension("missing.db");
        assert!(open_database(
            &missing,
            DatabaseOpenMode::ReadWrite,
            Duration::from_secs(1),
        )
        .is_err());
        assert!(!missing.exists());
    }

    #[cfg(windows)]
    #[test]
    #[allow(clippy::permissions_set_readonly_false)]
    fn windows_readonly_file_rejects_readwrite_open_without_fallback() {
        let database = TemporaryDatabase::new();
        {
            let mut connection = Connection::open(&database.0).expect("create database file");
            create_schema(&mut connection).expect("create database schema");
            connection
                .execute(
                    "INSERT INTO Main (lDate, mText) VALUES (1, 'read-only clip')",
                    [],
                )
                .expect("insert setup clip");
        }

        let mut permissions = fs::metadata(&database.0)
            .expect("read database attributes")
            .permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&database.0, permissions.clone()).expect("mark database read-only");

        assert!(open_database(
            &database.0,
            DatabaseOpenMode::ReadWrite,
            Duration::from_secs(1),
        )
        .is_err());
        assert!(database.0.exists());
        let reader = open_database(
            &database.0,
            DatabaseOpenMode::ReadOnly,
            Duration::from_secs(1),
        )
        .expect("open read-only database");
        let rows: i64 = reader
            .query_row("SELECT COUNT(*) FROM Main", [], |row| row.get(0))
            .expect("read database while write access is denied");
        assert_eq!(rows, 1);
        drop(reader);

        permissions.set_readonly(false);
        fs::set_permissions(&database.0, permissions)
            .expect("restore database write access for cleanup");
    }

    #[test]
    fn ensure_database_uses_local_fallback_but_defers_remote_drives() {
        let fallback = TemporaryDatabase::new();
        let preferred = fallback
            .0
            .with_file_name("missing-dir")
            .join("preferred.db");
        let outcome = ensure_database(&preferred, &fallback.0).expect("create fallback database");
        assert_eq!(outcome, EnsureDatabaseOutcome::Created(fallback.0.clone()));
        let connection = Connection::open(&fallback.0).expect("open fallback database");
        validate_current_schema(&connection).expect("validate fallback database");

        assert_eq!(
            ensure_database(&fallback.0, &preferred).expect("recognize existing database"),
            EnsureDatabaseOutcome::Existing(fallback.0.clone())
        );

        let remote_path = Path::new(r"Z:\Ditto\Ditto.db");
        assert_eq!(
            ensure_database(remote_path, &fallback.0).expect("defer unavailable remote drive"),
            EnsureDatabaseOutcome::Deferred(remote_path.to_path_buf())
        );
        assert!(fallback.0.exists());
        assert!(!preferred.exists());
    }

    #[test]
    fn unrecognized_database_rename_retains_contents_and_never_replaces() {
        let source = TemporaryDatabase::new();
        let expected_bad_name = source
            .0
            .file_name()
            .and_then(|name| name.to_str())
            .expect("test filename")
            .replace('.', "_BAD.");
        fs::write(&source.0, b"preserve unknown database").expect("write source file");
        let bad_path =
            preserve_unrecognized_database(&source.0).expect("rename unrecognized database");
        assert_eq!(
            bad_path.file_name().and_then(|name| name.to_str()),
            Some(expected_bad_name.as_str())
        );
        assert_eq!(
            fs::read(&bad_path).expect("read renamed database"),
            b"preserve unknown database"
        );
        assert!(!source.0.exists());
        fs::remove_file(&bad_path).expect("remove renamed test database");

        let collision_source = TemporaryDatabase::new();
        fs::write(&collision_source.0, b"source").expect("write collision source");
        let collision_target = collision_source.0.with_file_name(
            collision_source
                .0
                .file_name()
                .and_then(|name| name.to_str())
                .expect("test filename")
                .replace('.', "_BAD."),
        );
        fs::write(&collision_target, b"existing").expect("write collision target");
        assert!(preserve_unrecognized_database(&collision_source.0).is_err());
        assert_eq!(
            fs::read(&collision_source.0).expect("read preserved source"),
            b"source"
        );
        assert_eq!(
            fs::read(&collision_target).expect("read preserved collision target"),
            b"existing"
        );
        fs::remove_file(&collision_target).expect("remove collision target");
    }

    #[test]
    fn corrupt_database_is_rejected_and_retained_through_restore() {
        let corrupt = TemporaryDatabase::new();
        let backup = TemporaryDatabase::new();
        let restored = TemporaryDatabase::new();
        fs::write(
            &corrupt.0,
            include_bytes!("../../legacy-oracle/fixtures/database-corrupt.txt"),
        )
        .expect("write corrupt database fixture");
        let connection = open_database(
            &corrupt.0,
            DatabaseOpenMode::ReadWrite,
            Duration::from_secs(1),
        )
        .expect("open corrupt database file");
        assert!(validate_current_schema(&connection).is_err());
        drop(connection);

        backup_database(&corrupt.0, &backup.0).expect("gzip corrupt fixture");
        assert!(restore_database(&backup.0, &restored.0, 1_800_000_000).is_err());
        assert!(!restored.0.exists());

        let bad_path = preserve_unrecognized_database(&corrupt.0).expect("retain corrupt database");
        assert_eq!(
            fs::read(&bad_path).expect("read retained corrupt database"),
            include_bytes!("../../legacy-oracle/fixtures/database-corrupt.txt")
        );
        fs::remove_file(&bad_path).expect("remove retained test fixture");
    }

    #[test]
    fn concurrent_connections_observe_only_committed_database_values() {
        let database = TemporaryDatabase::new();
        {
            let mut connection = Connection::open(&database.0).expect("open database for setup");
            create_schema(&mut connection).expect("create database schema");
            connection
                .execute(
                    "INSERT INTO Main (lDate, mText) VALUES (1, 'before commit')",
                    [],
                )
                .expect("insert setup clip");
        }

        let writer = open_database(
            &database.0,
            DatabaseOpenMode::ReadWrite,
            Duration::from_secs(1),
        )
        .expect("open writer connection");
        let reader = open_database(
            &database.0,
            DatabaseOpenMode::ReadOnly,
            Duration::from_secs(1),
        )
        .expect("open reader connection");
        writer
            .execute_batch("BEGIN IMMEDIATE; UPDATE Main SET mText = 'after commit' WHERE lID = 1;")
            .expect("write uncommitted value");
        let value_before_commit: String = reader
            .query_row("SELECT mText FROM Main WHERE lID = 1", [], |row| row.get(0))
            .expect("read committed value");
        assert_eq!(value_before_commit, "before commit");
        writer.execute_batch("COMMIT;").expect("commit writer");
        let value_after_commit: String = reader
            .query_row("SELECT mText FROM Main WHERE lID = 1", [], |row| row.get(0))
            .expect("read committed update");
        assert_eq!(value_after_commit, "after commit");
    }

    #[test]
    fn closing_with_an_uncommitted_write_recovers_the_last_committed_state() {
        let database = TemporaryDatabase::new();
        {
            let mut connection = Connection::open(&database.0).expect("open database for setup");
            create_schema(&mut connection).expect("create database schema");
            connection
                .execute(
                    "INSERT INTO Main (lDate, mText) VALUES (1, 'committed')",
                    [],
                )
                .expect("insert committed clip");
            connection
                .execute_batch(
                    "BEGIN IMMEDIATE;
                     INSERT INTO Main (lDate, mText) VALUES (2, 'uncommitted');",
                )
                .expect("begin uncommitted write");
        }

        let connection = Connection::open(&database.0).expect("reopen after interrupted write");
        let integrity: String = connection
            .query_row("PRAGMA quick_check", [], |row| row.get(0))
            .expect("check recovered database");
        assert_eq!(integrity, "ok");
        let rows: Vec<String> = connection
            .prepare("SELECT mText FROM Main ORDER BY lDate")
            .expect("prepare recovered rows")
            .query_map([], |row| row.get(0))
            .expect("query recovered rows")
            .collect::<rusqlite::Result<_>>()
            .expect("read recovered rows");
        assert_eq!(rows, ["committed"]);
    }

    #[test]
    fn dto_v1_export_import_round_trips_description_and_zlib_payloads() {
        let mut source = Connection::open_in_memory().expect("open source database");
        create_schema(&mut source).expect("create source schema");
        source
            .execute(
                "INSERT INTO Main (lID, lDate, mText) VALUES (7, 1, 'Version one clip')",
                [],
            )
            .expect("insert source clip");
        source
            .execute(
                "INSERT INTO Data (lParentID, strClipBoardFormat, ooData)
                 VALUES (7, 'CF_TEXT', ?1)",
                [b"Ditto\0".as_slice()],
            )
            .expect("insert source payload");

        let destination = TemporaryDatabase::new();
        export_dto_v1(&source, &destination.0).expect("export DTO");
        let imported = import_dto_v1(&destination.0).expect("import DTO");

        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].description, "Version one clip");
        assert_eq!(imported[0].formats.len(), 1);
        assert_eq!(imported[0].formats[0].format_name, "CF_TEXT");
        assert_eq!(imported[0].formats[0].original_size, 6);
        assert_eq!(imported[0].formats[0].decompress().unwrap(), b"Ditto\0");
    }
}
