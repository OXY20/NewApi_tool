use crate::models::LogItem;
use std::collections::BTreeMap;

#[derive(Debug, Default)]
pub struct TokenSummary {
    pub requests: usize,
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write: i64,
    pub total: i64,
}

impl TokenSummary {
    pub fn add(&mut self, input: i64, output: i64, cache_read: i64, cache_write: i64) {
        self.requests += 1;
        self.input += input;
        self.output += output;
        self.cache_read += cache_read;
        self.cache_write += cache_write;
        self.total += input + output + cache_read + cache_write;
    }
}

pub fn aggregate(logs: &[LogItem]) -> (TokenSummary, BTreeMap<String, TokenSummary>) {
    let mut total = TokenSummary::default();
    let mut by_model: BTreeMap<String, TokenSummary> = BTreeMap::new();

    for log in logs {
        if log.log_type != 2 {
            continue;
        }
        let input = log.prompt_tokens.unwrap_or(0);
        let output = log.completion_tokens.unwrap_or(0);
        let other = log.parse_other();
        let cache_read = other.cache_tokens;
        let cache_write = other.cache_creation_tokens;

        total.add(input, output, cache_read, cache_write);

        let model = log.model_name.clone().unwrap_or_else(|| "unknown".to_string());
        by_model
            .entry(model)
            .or_default()
            .add(input, output, cache_read, cache_write);
    }

    (total, by_model)
}

fn fmt_num(n: i64) -> String {
    n.to_string()
        .as_bytes()
        .rchunks(3)
        .rev()
        .map(std::str::from_utf8)
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
        .join(",")
}

fn fmt_human(n: i64) -> String {
    let f = n as f64;
    if f >= 1_000_000_000.0 {
        format!("{:.2}B", f / 1_000_000_000.0)
    } else if f >= 1_000_000.0 {
        format!("{:.2}M", f / 1_000_000.0)
    } else if f >= 1_000.0 {
        format!("{:.2}K", f / 1_000.0)
    } else {
        format!("{}", n)
    }
}

pub fn print_summary(total: &TokenSummary, by_model: &BTreeMap<String, TokenSummary>) {
    println!("\n========== Token 使用汇总 ==========");
    println!("总请求数: {}", total.requests);
    println!("输入 tokens:      {}", fmt_num(total.input));
    println!("输出 tokens:      {}", fmt_num(total.output));
    println!("缓存读 tokens:    {}", fmt_num(total.cache_read));
    println!("缓存写 tokens:    {}", fmt_num(total.cache_write));
    println!(
        "合计 tokens:      {} ({})",
        fmt_num(total.total),
        fmt_human(total.total)
    );
    println!("=====================================\n");

    println!("{: <36} {: >12} {: >15} {: >15} {: >15} {: >15} {: >15}",
             "模型", "请求数", "输入", "输出", "缓存读", "缓存写", "合计");
    println!("{}", "-".repeat(140));
    for (model, s) in by_model {
        println!("{: <36} {: >12} {: >15} {: >15} {: >15} {: >15} {: >15}",
                 truncate(model, 35), s.requests, fmt_num(s.input), fmt_num(s.output), fmt_num(s.cache_read), fmt_num(s.cache_write), fmt_num(s.total));
    }
    println!();
}

fn truncate(s: &str, max_len: usize) -> String {
    if s.chars().count() <= max_len {
        s.to_string()
    } else {
        s.chars().take(max_len).collect::<String>() + "…"
    }
}
