use crate::models::LogItem;
use rusqlite::{params, Connection};

pub fn init_db(path: &str) -> anyhow::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute(
        "CREATE TABLE IF NOT EXISTS logs (
            id INTEGER PRIMARY KEY,
            user_id INTEGER,
            created_at INTEGER,
            log_type INTEGER,
            content TEXT,
            username TEXT,
            token_name TEXT,
            model_name TEXT,
            quota INTEGER,
            prompt_tokens INTEGER,
            completion_tokens INTEGER,
            use_time INTEGER,
            is_stream INTEGER,
            channel_id INTEGER,
            channel_name TEXT,
            token_id INTEGER,
            group_name TEXT,
            ip TEXT,
            request_id TEXT,
            upstream_request_id TEXT,
            other TEXT
        )",
        [],
    )?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_logs_created_at ON logs(created_at)",
        [],
    )?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_logs_username ON logs(username)",
        [],
    )?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_logs_model_name ON logs(model_name)",
        [],
    )?;
    Ok(conn)
}

pub fn insert_logs(conn: &mut Connection, logs: &[LogItem]) -> anyhow::Result<()> {
    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT OR REPLACE INTO logs (
                id, user_id, created_at, log_type, content, username, token_name, model_name,
                quota, prompt_tokens, completion_tokens, use_time, is_stream, channel_id,
                channel_name, token_id, group_name, ip, request_id, upstream_request_id, other
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)",
        )?;
        for log in logs {
            stmt.execute(params![
                log.id,
                log.user_id,
                log.created_at,
                log.log_type,
                log.content,
                log.username,
                log.token_name,
                log.model_name,
                log.quota,
                log.prompt_tokens,
                log.completion_tokens,
                log.use_time,
                log.is_stream.map(|b| b as i32),
                log.channel,
                log.channel_name,
                log.token_id,
                log.group,
                log.ip,
                log.request_id,
                log.upstream_request_id,
                log.other,
            ])?;
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn max_created_at(conn: &Connection) -> anyhow::Result<Option<i64>> {
    let mut stmt = conn.prepare("SELECT MAX(created_at) FROM logs WHERE log_type = 2")?;
    let value: Option<i64> = stmt.query_row([], |row| row.get(0))?;
    Ok(value)
}

pub fn load_all_logs(conn: &Connection) -> anyhow::Result<Vec<LogItem>> {
    let mut stmt = conn.prepare(
        "SELECT id, user_id, created_at, log_type, content, username, token_name, model_name,
                quota, prompt_tokens, completion_tokens, use_time, is_stream, channel_id,
                channel_name, token_id, group_name, ip, request_id, upstream_request_id, other
         FROM logs ORDER BY created_at DESC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(LogItem {
            id: row.get(0)?,
            user_id: row.get(1)?,
            created_at: row.get(2)?,
            log_type: row.get(3)?,
            content: row.get(4)?,
            username: row.get(5)?,
            token_name: row.get(6)?,
            model_name: row.get(7)?,
            quota: row.get(8)?,
            prompt_tokens: row.get(9)?,
            completion_tokens: row.get(10)?,
            use_time: row.get(11)?,
            is_stream: row.get::<_, Option<i32>>(12)?.map(|i| i != 0),
            channel: row.get(13)?,
            channel_name: row.get(14)?,
            token_id: row.get(15)?,
            group: row.get(16)?,
            ip: row.get(17)?,
            request_id: row.get(18)?,
            upstream_request_id: row.get(19)?,
            other: row.get(20)?,
        })
    })?;
    let mut logs = Vec::new();
    for row in rows {
        logs.push(row?);
    }
    Ok(logs)
}
