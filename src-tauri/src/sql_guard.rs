//! The check every query passes before DocAsk hands it over to be run on a real database:
//! one read-only statement, understood by a SQL parser, written out again from what was parsed
//! (so comments, hints and client commands such as `HOST` or `:!!` never reach the database tool).
//!
//! This is a second line of defence. A SELECT can still call a function with side effects that is
//! not on the list below, so the database account itself must be read-only.

use crate::errors::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use sqlparser::ast::{SetExpr, Statement};
use sqlparser::dialect::{Dialect, MsSqlDialect, MySqlDialect, OracleDialect, PostgreSqlDialect};
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, Tokenizer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Oracle,
    Sqlserver,
    Postgres,
    Mysql,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Oracle => "Oracle",
            Kind::Sqlserver => "SQL Server",
            Kind::Postgres => "PostgreSQL",
            Kind::Mysql => "MySQL",
        }
    }

    fn dialect(self) -> Box<dyn Dialect> {
        match self {
            Kind::Oracle => Box::new(OracleDialect {}),
            Kind::Sqlserver => Box::new(MsSqlDialect {}),
            Kind::Postgres => Box::new(PostgreSqlDialect {}),
            Kind::Mysql => Box::new(MySqlDialect {}),
        }
    }
}

/// Words that change data or take locks. Looked for as bare words anywhere in the parsed query, so
/// `WITH x AS (DELETE …)`, `SELECT … INTO` and `FOR UPDATE` are all caught. A quoted name or a
/// string with the same text is fine.
const FORBIDDEN: &[&str] = &[
    "INSERT", "UPDATE", "DELETE", "MERGE", "INTO", "CREATE", "ALTER", "DROP", "TRUNCATE", "GRANT", "REVOKE", "EXEC",
    "EXECUTE", "CALL", "COMMIT", "ROLLBACK", "TABLOCK", "TABLOCKX", "UPDLOCK", "XLOCK", "HOLDLOCK",
];

/// Functions (or their packages) that reach outside the query: files, network, other servers, sleeps, state.
const FORBIDDEN_FN: &[&str] = &[
    "DBMS_", "UTL_", "PG_", "LO_", "DBLINK", "OPENROWSET", "OPENQUERY", "OPENDATASOURCE", "XP_", "SP_", "LOAD_FILE",
    "SYS_EXEC", "SYS_EVAL", "SLEEP", "BENCHMARK", "GET_LOCK", "NEXTVAL", "SETVAL", "SET_CONFIG", "HTTPURITYPE",
    "QUERY_TO_XML",
];

fn no(m: impl AsRef<str>) -> AppError {
    AppError::new("sql_blocked", m)
}

/// The query as it may be run, limited to `max_rows`, or why it may not.
pub fn check(kind: Kind, sql: &str, max_rows: u32) -> AppResult<String> {
    let d = kind.dialect();
    if sql.contains(['{', '}']) {
        return Err(no("ยังมีค่าที่ต้องแทน เช่น {EMPLID} — แก้เป็นค่าจริงก่อน"));
    }
    let mut parsed = Parser::parse_sql(d.as_ref(), sql).map_err(|_| no("อ่าน SQL นี้ไม่ออก จึงไม่ให้รัน — ตรวจว่าเป็น SELECT คำสั่งเดียว และเลือกชนิดฐานข้อมูลถูกต้อง"))?;
    if parsed.len() != 1 {
        return Err(no("รันได้ครั้งละ 1 คำสั่ง"));
    }
    let query = match parsed.remove(0) {
        Statement::Query(q) => q,
        _ => return Err(no("รันได้เฉพาะ SELECT — คำสั่งอื่นอาจแก้ข้อมูล")),
    };
    if !query.locks.is_empty() || !reads(&query.body) {
        return Err(no("รันได้เฉพาะ SELECT ที่ไม่ล็อกหรือแก้ข้อมูล"));
    }
    let limited = query.limit_clause.is_some() || query.fetch.is_some();
    let text = query.to_string();
    scan(d.as_ref(), &text)?;
    Ok(match kind {
        // works on every Oracle version, whatever the query already limits
        Kind::Oracle => format!("SELECT * FROM (\n{text}\n) WHERE ROWNUM <= {max_rows}"),
        Kind::Sqlserver => format!("SET ROWCOUNT {max_rows};\n{text};\nSET ROWCOUNT 0;"),
        Kind::Postgres | Kind::Mysql if limited => text,
        Kind::Postgres | Kind::Mysql => format!("{text}\nLIMIT {max_rows}"),
    })
}

fn reads(body: &SetExpr) -> bool {
    match body {
        SetExpr::Select(_) => true,
        SetExpr::Query(q) => q.locks.is_empty() && reads(&q.body),
        SetExpr::SetOperation { left, right, .. } => reads(left) && reads(right),
        _ => false,
    }
}

fn scan(d: &dyn Dialect, sql: &str) -> AppResult<()> {
    let tokens: Vec<Token> = Tokenizer::new(d, sql)
        .tokenize()
        .map_err(|_| no("อ่าน SQL นี้ไม่ออก จึงไม่ให้รัน"))?
        .into_iter()
        .filter(|t| !matches!(t, Token::Whitespace(_)))
        .collect();
    for (i, t) in tokens.iter().enumerate() {
        let Token::Word(w) = t else { continue };
        let up = w.value.to_ascii_uppercase();
        if w.quote_style.is_none() && FORBIDDEN.contains(&up.as_str()) {
            return Err(no(format!("ไม่ให้รัน เพราะมีคำสั่ง {up} ซึ่งอาจแก้หรือล็อกข้อมูล")));
        }
        // `name(` or `package.name(`; Oracle sequences are read as `seq.NEXTVAL` without brackets
        let called = matches!(tokens.get(i + 1), Some(Token::LParen | Token::Period)) || up == "NEXTVAL";
        if called && FORBIDDEN_FN.iter().any(|f| if f.ends_with('_') { up.starts_with(f) } else { up == *f || (*f == "DBLINK" && up.starts_with(f)) }) {
            return Err(no(format!("ไม่ให้รัน เพราะเรียก {up} ซึ่งทำมากกว่าอ่านข้อมูล")));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Kind; 4] = [Kind::Oracle, Kind::Sqlserver, Kind::Postgres, Kind::Mysql];

    #[test]
    fn reads_pass_on_every_database() {
        for k in ALL {
            for sql in [
                "SELECT COUNT(*) FROM PS_DEPT_TBL",
                "SELECT A.EMPLID, B.DESCR FROM PS_JOB A JOIN PS_DEPT_TBL B ON A.DEPTID = B.DEPTID WHERE A.EFFDT = (SELECT MAX(X.EFFDT) FROM PS_JOB X WHERE X.EMPLID = A.EMPLID) ORDER BY A.EMPLID",
                "WITH J AS (SELECT EMPLID FROM PS_JOB) SELECT EMPLID FROM J UNION ALL SELECT EMPLID FROM PS_PERSON;",
                "SELECT 'DROP TABLE x; DELETE' AS T FROM PS_JOB WHERE NAME LIKE 'ก%'",
            ] {
                let out = check(k, sql, 50).unwrap_or_else(|e| panic!("{k:?} {sql}: {}", e.message));
                assert!(out.contains("50"), "{k:?} has no row limit: {out}");
            }
        }
    }

    #[test]
    fn oracle_syntax_from_peoplesoft_queries() {
        for sql in [
            "SELECT A.EMPLID FROM PS_JOB A, PS_DEPT_TBL B WHERE A.DEPTID = B.DEPTID(+) AND A.EFFDT <= SYSDATE",
            "SELECT NVL(A.DEPTID, ' '), TO_CHAR(A.EFFDT, 'YYYY-MM-DD') FROM SYSADM.PS_JOB A WHERE A.EFFDT >= TO_DATE('2026-01-01','YYYY-MM-DD')",
            "SELECT ROW_NUMBER() OVER (PARTITION BY EMPLID ORDER BY EFFDT DESC, EFFSEQ DESC) AS RN FROM PS_JOB",
        ] {
            check(Kind::Oracle, sql, 10).unwrap_or_else(|e| panic!("{sql}: {}", e.message));
        }
    }

    #[test]
    fn anything_that_writes_or_locks_is_refused() {
        for k in ALL {
            for sql in [
                "UPDATE PS_JOB SET DEPTID = 'X'",
                "DELETE FROM PS_JOB",
                "INSERT INTO T VALUES (1)",
                "DROP TABLE PS_JOB",
                "TRUNCATE TABLE PS_JOB",
                "SELECT * INTO NEWT FROM PS_JOB",
                "SELECT * FROM PS_JOB FOR UPDATE",
                "SELECT 1 FROM T; DELETE FROM T",
                "SELECT * FROM (SELECT * FROM PS_JOB FOR UPDATE) X",
                "WITH X AS (DELETE FROM T RETURNING *) SELECT * FROM X",
                "EXEC xp_cmdshell 'dir'",
                "BEGIN NULL; END;",
                "",
                "not sql",
                "SELECT * FROM PS_JOB WHERE EMPLID = '{EMPLID}'",
            ] {
                assert!(check(k, sql, 10).is_err(), "{k:?} allowed: {sql}");
            }
        }
    }

    #[test]
    fn functions_with_side_effects_are_refused() {
        for (k, sql) in [
            (Kind::Oracle, "SELECT UTL_HTTP.REQUEST('http://x') FROM DUAL"),
            (Kind::Oracle, "SELECT DBMS_LOCK.X(1) FROM DUAL"),
            (Kind::Oracle, "SELECT MY_SEQ.NEXTVAL FROM DUAL"),
            (Kind::Sqlserver, "SELECT * FROM OPENROWSET('a', 'b', 'c') AS X"),
            (Kind::Postgres, "SELECT pg_read_file('/etc/passwd')"),
            (Kind::Postgres, "SELECT \"pg_sleep\"(10)"),
            (Kind::Postgres, "SELECT * FROM dblink_exec('x', 'y')"),
            (Kind::Mysql, "SELECT LOAD_FILE('/etc/passwd')"),
            (Kind::Mysql, "SELECT SLEEP(10)"),
        ] {
            assert!(check(k, sql, 10).is_err(), "{k:?} allowed: {sql}");
        }
    }

    #[test]
    fn client_commands_never_come_out() {
        for k in ALL {
            for sql in ["HOST dir", "! dir", "@script.sql", ":!! dir", "SELECT 1 FROM T\nHOST dir\n/", "SELECT 1 FROM T\n:!! dir", "SELECT 1 FROM T\n@evil.sql"] {
                if let Ok(out) = check(k, sql, 10) {
                    let bad = out.lines().any(|l| ["HOST", "!", "@", ":"].iter().any(|p| l.trim_start().to_uppercase().starts_with(p)));
                    assert!(!bad, "{k:?} {sql} → {out}");
                }
            }
            let out = check(k, "SELECT 1 /* hidden */ FROM T -- note", 10).unwrap();
            assert!(!out.contains("hidden") && !out.contains("note"), "{out}");
        }
    }

    #[test]
    fn row_limit_per_database() {
        assert!(check(Kind::Oracle, "SELECT 1 FROM T", 7).unwrap().ends_with("WHERE ROWNUM <= 7"));
        assert!(check(Kind::Sqlserver, "SELECT 1 FROM T", 7).unwrap().starts_with("SET ROWCOUNT 7;"));
        assert_eq!(check(Kind::Postgres, "SELECT 1 FROM T LIMIT 3", 7).unwrap(), "SELECT 1 FROM T LIMIT 3");
        assert!(check(Kind::Mysql, "SELECT 1 FROM T", 7).unwrap().ends_with("LIMIT 7"));
    }
}
