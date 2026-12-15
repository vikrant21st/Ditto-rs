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
INSERT INTO Main (lDate, mText, CRC, bIsGroup) VALUES
    (1700000000, 'Sanitized sample', 12345, 0),
    (1700000001, 'Unicode sample: café', 67890, 0);
INSERT INTO Data (lParentID, strClipBoardFormat, ooData) VALUES
    (1, 'CF_UNICODETEXT', X'530061006D0070006C0065000000');
