//! Every token and node kind of the lossless UW core v0 syntax tree.
//!
//! Words are not split into keyword kinds: `WORD` carries identifiers and keywords alike, and the
//! parser checks the few words that matter in context. The kind list is the single source for both
//! the lexer and the parser and follows `docs/bilgi/derleyici/FMT.md` §3.2-§3.3.

/// A token or node kind of the UW CST.
///
/// The `u16` values are stable within a process only; rowan stores them in green nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
#[allow(non_camel_case_types)]
pub enum SyntaxKind {
    // ---- Trivia and line breaks -------------------------------------------------------------
    /// Spaces, tabs, lone `\r` and UTF-8 BOM (never line feeds).
    WHITESPACE,
    /// `//` up to, but not including, the line feed.
    COMMENT,
    /// A meaningful line break token (`\n`): statements and items end at line boundaries.
    NEWLINE,

    // ---- Literal and word tokens ------------------------------------------------------------
    WORD,
    NUMBER,
    PERCENT,
    RATE,
    DURATION,
    COLOR,
    STRING,

    // ---- Lexer error carriers (still tokens, so every byte stays in the tree) ----------------
    ERROR_CHAR,
    BAD_STRING,
    BAD_COLOR,
    DOLLAR,

    // ---- Punctuation and operators ----------------------------------------------------------
    L_PAREN,
    R_PAREN,
    L_BRACE,
    R_BRACE,
    L_BRACKET,
    R_BRACKET,
    COMMA,
    COLON,
    DOT,
    DOTDOT,
    EQ,
    PLUS_EQ,
    MINUS_EQ,
    STAR_EQ,
    SLASH_EQ,
    PERCENT_EQ,
    EQEQ,
    NEQ,
    LT,
    LE,
    GT,
    GE,
    PLUS,
    MINUS,
    STAR,
    SLASH,
    REM,
    AMP,
    CARET,
    SHL,
    SHR,
    PIPE,
    /// Virtual end marker returned by the lexer; it has no bytes and is never written to the tree.
    EOF,

    // ---- File and items ---------------------------------------------------------------------
    FILE,
    IMPORT,
    CONST,
    LET_ITEM,
    VAR,
    FN,
    ON,
    EVENT,
    WHILE_ITEM,
    EVERY_ITEM,
    SCREEN,
    MENU,
    EXTEND,
    TALK,
    NEW_RECORD,
    NEW_MENU_OPTION,
    CLASS,
    OVERRIDE,
    FOR_ITEM,
    WHEN_BLOCK,
    MIGRATE,
    MENU_OPTION,
    CLASS_FIELD,
    RECORD_HANDLER,
    RECORD_ID_TEMPLATE,
    RAW_RECORD_BODY,

    // ---- Blocks, statements and declarations ------------------------------------------------
    BLOCK,
    PARAM_LIST,
    PARAM,
    ARG_LIST,
    ARG,
    TYPE,
    RECORD_FIELD,
    RECORD,
    STMT_LET,
    STMT_ASSIGN,
    STMT_SET_INDEX,
    STMT_IF,
    STMT_FOR,
    STMT_WHILE,
    STMT_RETURN,
    STMT_BREAK,
    STMT_CONTINUE,
    STMT_AFTER,
    STMT_WAIT,
    STMT_START,
    STMT_EMIT,
    STMT_REQUIRE,
    STMT_ATTEMPT,
    STMT_CALL,
    MS_BLOCK,
    MS_OP,
    MS_ARG,

    // ---- Expressions ------------------------------------------------------------------------
    LITERAL,
    PATH,
    CALL,
    BINARY,
    UNARY,
    TUPLE,
    LIST,
    INDEX,
    PAREN,
    TEXT,
    START_EXPR,
    WAIT_EXPR,
    AFTER_EXPR,
    AGGREGATE,
    RANGE,
    ELSE_BLOCK,

    // ---- Error recovery ---------------------------------------------------------------------
    /// Wraps tokens the parser could not fit into the grammar; lossless by construction.
    ERROR,
}

use SyntaxKind::*;

impl SyntaxKind {
    /// Token kinds (including trivia, error carriers and the virtual EOF).
    pub fn is_token(self) -> bool {
        (self as u16) <= (EOF as u16)
    }

    pub fn is_node(self) -> bool {
        !self.is_token()
    }

    pub fn is_trivia(self) -> bool {
        matches!(self, WHITESPACE | COMMENT)
    }

    /// True for tokens that carry source bytes and may appear in a green tree.
    pub fn is_tree_token(self) -> bool {
        self.is_token() && self != EOF
    }

    pub fn name(self) -> &'static str {
        match self {
            WHITESPACE => "WHITESPACE",
            COMMENT => "COMMENT",
            NEWLINE => "NEWLINE",
            WORD => "WORD",
            NUMBER => "NUMBER",
            PERCENT => "PERCENT",
            RATE => "RATE",
            DURATION => "DURATION",
            COLOR => "COLOR",
            STRING => "STRING",
            ERROR_CHAR => "ERROR_CHAR",
            BAD_STRING => "BAD_STRING",
            BAD_COLOR => "BAD_COLOR",
            DOLLAR => "DOLLAR",
            L_PAREN => "L_PAREN",
            R_PAREN => "R_PAREN",
            L_BRACE => "L_BRACE",
            R_BRACE => "R_BRACE",
            L_BRACKET => "L_BRACKET",
            R_BRACKET => "R_BRACKET",
            COMMA => "COMMA",
            COLON => "COLON",
            DOT => "DOT",
            DOTDOT => "DOTDOT",
            EQ => "EQ",
            PLUS_EQ => "PLUS_EQ",
            MINUS_EQ => "MINUS_EQ",
            STAR_EQ => "STAR_EQ",
            SLASH_EQ => "SLASH_EQ",
            PERCENT_EQ => "PERCENT_EQ",
            EQEQ => "EQEQ",
            NEQ => "NEQ",
            LT => "LT",
            LE => "LE",
            GT => "GT",
            GE => "GE",
            PLUS => "PLUS",
            MINUS => "MINUS",
            STAR => "STAR",
            SLASH => "SLASH",
            REM => "REM",
            AMP => "AMP",
            CARET => "CARET",
            SHL => "SHL",
            SHR => "SHR",
            PIPE => "PIPE",
            EOF => "EOF",
            FILE => "FILE",
            IMPORT => "IMPORT",
            CONST => "CONST",
            LET_ITEM => "LET_ITEM",
            VAR => "VAR",
            FN => "FN",
            ON => "ON",
            EVENT => "EVENT",
            WHILE_ITEM => "WHILE_ITEM",
            EVERY_ITEM => "EVERY_ITEM",
            SCREEN => "SCREEN",
            MENU => "MENU",
            EXTEND => "EXTEND",
            TALK => "TALK",
            NEW_RECORD => "NEW_RECORD",
            NEW_MENU_OPTION => "NEW_MENU_OPTION",
            CLASS => "CLASS",
            OVERRIDE => "OVERRIDE",
            FOR_ITEM => "FOR_ITEM",
            WHEN_BLOCK => "WHEN_BLOCK",
            MIGRATE => "MIGRATE",
            MENU_OPTION => "MENU_OPTION",
            CLASS_FIELD => "CLASS_FIELD",
            RECORD_HANDLER => "RECORD_HANDLER",
            RECORD_ID_TEMPLATE => "RECORD_ID_TEMPLATE",
            RAW_RECORD_BODY => "RAW_RECORD_BODY",
            BLOCK => "BLOCK",
            PARAM_LIST => "PARAM_LIST",
            PARAM => "PARAM",
            ARG_LIST => "ARG_LIST",
            ARG => "ARG",
            TYPE => "TYPE",
            RECORD_FIELD => "RECORD_FIELD",
            RECORD => "RECORD",
            STMT_LET => "STMT_LET",
            STMT_ASSIGN => "STMT_ASSIGN",
            STMT_SET_INDEX => "STMT_SET_INDEX",
            STMT_IF => "STMT_IF",
            STMT_FOR => "STMT_FOR",
            STMT_WHILE => "STMT_WHILE",
            STMT_RETURN => "STMT_RETURN",
            STMT_BREAK => "STMT_BREAK",
            STMT_CONTINUE => "STMT_CONTINUE",
            STMT_AFTER => "STMT_AFTER",
            STMT_WAIT => "STMT_WAIT",
            STMT_START => "STMT_START",
            STMT_EMIT => "STMT_EMIT",
            STMT_REQUIRE => "STMT_REQUIRE",
            STMT_ATTEMPT => "STMT_ATTEMPT",
            STMT_CALL => "STMT_CALL",
            MS_BLOCK => "MS_BLOCK",
            MS_OP => "MS_OP",
            MS_ARG => "MS_ARG",
            LITERAL => "LITERAL",
            PATH => "PATH",
            CALL => "CALL",
            BINARY => "BINARY",
            UNARY => "UNARY",
            TUPLE => "TUPLE",
            LIST => "LIST",
            INDEX => "INDEX",
            PAREN => "PAREN",
            TEXT => "TEXT",
            START_EXPR => "START_EXPR",
            WAIT_EXPR => "WAIT_EXPR",
            AFTER_EXPR => "AFTER_EXPR",
            AGGREGATE => "AGGREGATE",
            RANGE => "RANGE",
            ELSE_BLOCK => "ELSE_BLOCK",
            ERROR => "ERROR",
        }
    }
}

impl From<u16> for SyntaxKind {
    fn from(raw: u16) -> Self {
        assert!((raw as usize) < KIND_COUNT, "invalid SyntaxKind raw value {raw}");
        KIND_TABLE[raw as usize]
    }
}

impl From<SyntaxKind> for u16 {
    fn from(kind: SyntaxKind) -> Self {
        kind as u16
    }
}

const KIND_COUNT: usize = ERROR as usize + 1;

const KIND_TABLE: [SyntaxKind; KIND_COUNT] = {
    // The table is built from the enum discriminant list below; keep it in declaration order.
    let all = [
        WHITESPACE, COMMENT, NEWLINE, WORD, NUMBER, PERCENT, RATE, DURATION, COLOR, STRING, ERROR_CHAR,
        BAD_STRING, BAD_COLOR, DOLLAR, L_PAREN, R_PAREN, L_BRACE, R_BRACE, L_BRACKET, R_BRACKET, COMMA,
        COLON, DOT, DOTDOT, EQ, PLUS_EQ, MINUS_EQ, STAR_EQ, SLASH_EQ, PERCENT_EQ, EQEQ, NEQ, LT, LE, GT,
        GE, PLUS, MINUS, STAR, SLASH, REM, AMP, CARET, SHL, SHR, PIPE, EOF, FILE, IMPORT, CONST,
        LET_ITEM, VAR, FN, ON, EVENT, WHILE_ITEM, EVERY_ITEM, SCREEN, MENU, EXTEND, TALK, NEW_RECORD,
        NEW_MENU_OPTION, CLASS, OVERRIDE, FOR_ITEM, WHEN_BLOCK, MIGRATE, MENU_OPTION, CLASS_FIELD,
        RECORD_HANDLER, RECORD_ID_TEMPLATE, RAW_RECORD_BODY, BLOCK, PARAM_LIST, PARAM, ARG_LIST, ARG,
        TYPE, RECORD_FIELD, RECORD, STMT_LET, STMT_ASSIGN, STMT_SET_INDEX, STMT_IF, STMT_FOR,
        STMT_WHILE, STMT_RETURN, STMT_BREAK, STMT_CONTINUE, STMT_AFTER, STMT_WAIT, STMT_START,
        STMT_EMIT, STMT_REQUIRE, STMT_ATTEMPT, STMT_CALL, MS_BLOCK, MS_OP, MS_ARG, LITERAL, PATH, CALL,
        BINARY, UNARY, TUPLE, LIST, INDEX, PAREN, TEXT, START_EXPR, WAIT_EXPR, AFTER_EXPR, AGGREGATE,
        RANGE, ELSE_BLOCK, ERROR,
    ];
    let mut table = [WHITESPACE; KIND_COUNT];
    let mut i = 0;
    while i < KIND_COUNT {
        assert!(all[i] as usize == i, "SyntaxKind table must match discriminants");
        table[i] = all[i];
        i += 1;
    }
    table
};
