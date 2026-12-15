CREATE TABLE Main (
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
CREATE INDEX Main_Date ON Main(lDate DESC);
INSERT INTO Main (lDate, mText, CRC, bIsGroup) VALUES
    (1700000000, 'Legacy clip', 12345, 0),
    (0, 'Legacy clip with zero date', 67890, 0);
INSERT INTO Data (lParentID, strClipBoardFormat, ooData) VALUES
    (1, 'CF_UNICODETEXT', X'530061006D0070006C0065000000');
