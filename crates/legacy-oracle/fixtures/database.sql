CREATE TABLE Main (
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
CREATE TABLE Data (
    lID INTEGER PRIMARY KEY AUTOINCREMENT,
    lParentID INTEGER,
    strClipBoardFormat TEXT,
    ooData BLOB
);
CREATE TABLE Types (
    lID INTEGER PRIMARY KEY AUTOINCREMENT,
    TypeText TEXT
);
CREATE TABLE CopyBuffers (
    lID INTEGER PRIMARY KEY AUTOINCREMENT,
    lClipID INTEGER,
    lCopyBuffer INTEGER
);
CREATE TABLE MainDeletes (
    clipID INTEGER,
    modifiedDate
);
CREATE UNIQUE INDEX Main_ID ON Main(lID ASC);
CREATE UNIQUE INDEX Data_ID ON Data(lID ASC);
CREATE INDEX Main_ClipOrder ON Main(clipOrder DESC);
CREATE INDEX Main_ClipGroupOrder ON Main(clipGroupOrder DESC);
CREATE INDEX Main_ParentId ON Main(lParentID DESC);
CREATE INDEX Main_IsGroup ON Main(bIsGroup DESC);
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
CREATE TRIGGER delete_data_trigger BEFORE DELETE ON Main FOR EACH ROW
BEGIN
    INSERT INTO MainDeletes VALUES(old.lID, datetime('now'));
END;
CREATE TRIGGER MainDeletes_delete_data_trigger BEFORE DELETE ON MainDeletes FOR EACH ROW
BEGIN
    DELETE FROM CopyBuffers WHERE lClipID = old.clipID;
    DELETE FROM Data WHERE lParentID = old.clipID;
END;
INSERT INTO Main (lDate, mText, CRC, bIsGroup) VALUES
    (1700000000, 'Sanitized sample', 12345, 0),
    (1700000001, 'Unicode sample: café', 67890, 0);
INSERT INTO Data (lParentID, strClipBoardFormat, ooData) VALUES
    (1, 'CF_UNICODETEXT', X'530061006D0070006C0065000000');
