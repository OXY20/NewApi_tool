use crate::models::LogItem;
use crate::stats::{aggregate, TokenSummary};
use chrono::{Datelike, Timelike};
use std::collections::BTreeMap;

fn beijing_offset() -> chrono::FixedOffset {
    chrono::FixedOffset::east_opt(8 * 3600).expect("valid +8 offset")
}

fn beijing_date(ts: i64) -> Option<chrono::NaiveDate> {
    Some(
        chrono::DateTime::from_timestamp(ts, 0)?
            .with_timezone(&beijing_offset())
            .date_naive(),
    )
}

fn beijing_today() -> chrono::NaiveDate {
    chrono::Utc::now()
        .with_timezone(&beijing_offset())
        .date_naive()
}

fn log_total_tokens(log: &LogItem) -> i64 {
    let other = log.parse_other();
    log.prompt_tokens.unwrap_or(0)
        + log.completion_tokens.unwrap_or(0)
        + other.cache_tokens
        + other.cache_creation_tokens
}

fn daily_totals(logs: &[LogItem]) -> BTreeMap<chrono::NaiveDate, i64> {
    let mut map = BTreeMap::new();
    for log in logs {
        if log.log_type != 2 {
            continue;
        }
        if let Some(date) = beijing_date(log.created_at) {
            *map.entry(date).or_insert(0) += log_total_tokens(log);
        }
    }
    map
}

fn generate_heatmap_html(
    daily: &BTreeMap<chrono::NaiveDate, i64>,
    stats_html: &str,
) -> String {
    let today = beijing_today();
    let max_date = daily.keys().last().copied().unwrap_or(today).min(today);
    let min_date = max_date - chrono::Duration::days(180);
    let max_value = *daily.values().max().unwrap_or(&1).max(&1);

    let start_pad = min_date.weekday().num_days_from_monday() as i64;
    let end_pad = 6 - max_date.weekday().num_days_from_monday() as i64;
    let heatmap_start = min_date - chrono::Duration::days(start_pad);
    let heatmap_end = max_date + chrono::Duration::days(end_pad);

    let mut weeks: Vec<Vec<(chrono::NaiveDate, i64)>> = Vec::new();
    let mut current_week = Vec::with_capacity(7);
    let mut current = heatmap_start;
    while current <= heatmap_end {
        let value = daily.get(&current).copied().unwrap_or(0);
        current_week.push((current, value));
        if current.weekday() == chrono::Weekday::Sun {
            weeks.push(current_week);
            current_week = Vec::with_capacity(7);
        }
        current += chrono::Duration::days(1);
    }

    if weeks.is_empty() {
        return String::new();
    }

    let week_count = weeks.len();

    let color = |value: i64| -> String {
        if value == 0 {
            return "#ebedf0".to_string();
        }
        let ratio = (value as f64 / max_value as f64).min(1.0);
        match ratio {
            r if r < 0.2 => "#bfdbfe",
            r if r < 0.4 => "#60a5fa",
            r if r < 0.6 => "#3b82f6",
            r if r < 0.8 => "#2563eb",
            _ => "#1e3a8a",
        }
        .to_string()
    };

    let day_labels = ["一", "二", "三", "四", "五", "六", "日"];

    // 月份标签
    #[derive(Debug)]
    struct MonthLabel {
        label: String,
        start_week: usize,
        span: usize,
    }
    let mut month_labels: Vec<MonthLabel> = Vec::new();
    for (idx, week) in weeks.iter().enumerate() {
        if let Some((date, _)) = week.first() {
            let label = format!("{}月", date.month());
            if let Some(last) = month_labels.last_mut()
                && last.label == label
            {
                last.span += 1;
                continue;
            }
            month_labels.push(MonthLabel {
                label,
                start_week: idx,
                span: 1,
            });
        }
    }

    let month_labels_html = month_labels
        .iter()
        .map(|m| {
            format!(
                "<div class=\"month-label\" style=\"grid-column: {} / span {}\"; grid-row: 1;\">{}</div>",
                m.start_week + 2,
                m.span,
                m.label
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let day_labels_html = (0..7)
        .map(|d| {
            format!(
                "<div class=\"day-label\" style=\"grid-column: 1; grid-row: {};\">{}</div>",
                d + 2,
                day_labels[d]
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let cells_html = weeks
        .iter()
        .enumerate()
        .flat_map(|(w_idx, week)| {
            week.iter().enumerate().map(move |(d_idx, (date, value))| {
                if *date > today {
                    return format!(
                        "<div class=\"cell\" style=\"grid-column: {}; grid-row: {}; visibility: hidden;\"></div>",
                        w_idx + 2,
                        d_idx + 2,
                    );
                }
                let title = if *value == 0 {
                    format!("{}\n无数据", date.format("%Y-%m-%d"))
                } else {
                    format!("{}\n{}", date.format("%Y-%m-%d"), fmt_human(*value))
                };
                format!(
                    "<div class=\"cell\" style=\"grid-column: {}; grid-row: {}; background-color: {};\" title=\"{}\"></div>",
                    w_idx + 2,
                    d_idx + 2,
                    color(*value),
                    title
                )
            })
        })
        .collect::<Vec<_>>()
        .join("");

    format!(
        r#"<div class="heatmap-wrap">
            <div class="heatmap-header">
                <h3>热力图</h3>
            </div>
            <div class="heatmap-content">
                <div class="heatmap-left">
                    <div class="heatmap-body">
                        <div class="heatmap-grid" style="grid-template-columns: auto repeat({week_count}, 15px);">
                            {month_labels_html}
                            {day_labels_html}
                            {cells_html}
                        </div>
                    </div>
                    <div class="heatmap-legend">
                        <span>少</span>
                        <span class="legend-cell" style="background-color: #ebedf0"></span>
                        <span class="legend-cell" style="background-color: #bfdbfe"></span>
                        <span class="legend-cell" style="background-color: #60a5fa"></span>
                        <span class="legend-cell" style="background-color: #3b82f6"></span>
                        <span class="legend-cell" style="background-color: #2563eb"></span>
                        <span class="legend-cell" style="background-color: #1e3a8a"></span>
                        <span>多</span>
                    </div>
                </div>
                {stats_html}
            </div>
        </div>"#
    )
}

fn generate_stats_html(daily: &BTreeMap<chrono::NaiveDate, i64>) -> String {
    let today = beijing_today();

    let today_value = daily.get(&today).copied().unwrap_or(0);

    let week_start = today - chrono::Duration::days(today.weekday().num_days_from_monday() as i64);
    let week_end = week_start + chrono::Duration::days(6);
    let mut week_value = 0i64;
    let mut d = week_start;
    while d <= week_end {
        week_value += daily.get(&d).copied().unwrap_or(0);
        d += chrono::Duration::days(1);
    }

    let month_value: i64 = daily
        .iter()
        .filter(|(d, _)| d.year() == today.year() && d.month() == today.month())
        .map(|(_, v)| *v)
        .sum();

    let cards = [
        ("本月用量", month_value),
        ("本周用量", week_value),
        ("今日用量", today_value),
    ];

    let cards_html = cards
        .iter()
        .map(|(label, value)| {
            format!(
                r#"<div class="stat-card">
                    <div class="stat-value">{}</div>
                    <div class="stat-label">{}</div>
                    <div class="stat-detail">{}</div>
                </div>"#,
                fmt_human(*value),
                label,
                fmt_num(*value)
            )
        })
        .collect::<Vec<_>>()
        .join("");

    format!(
        r#"<div class="heatmap-stats">
            {}
        </div>"#,
        cards_html
    )
}

fn generate_trend_html(daily: &BTreeMap<chrono::NaiveDate, i64>, logs: &[LogItem]) -> String {
    let today = beijing_today();
    let max_date = daily.keys().last().copied().unwrap_or(today).min(today);
    let min_date = daily.keys().next().copied().unwrap_or(today);

    let mut dates_full: Vec<chrono::NaiveDate> = Vec::new();
    let mut labels_full = Vec::new();
    let mut values_full = Vec::new();
    let mut current = min_date;
    while current <= max_date {
        let value = daily.get(&current).copied().unwrap_or(0);
        dates_full.push(current);
        labels_full.push(format!("'{}'", current.format("%-m/%-d")));
        values_full.push(value.to_string());
        current += chrono::Duration::days(1);
    }

    let total_len = labels_full.len();
    let labels_full_js = labels_full.join(",");
    let values_full_js = values_full.join(",");

    let month_start = dates_full
        .iter()
        .position(|d| d.year() == today.year() && d.month() == today.month())
        .unwrap_or(0);
    let week_start_date =
        today - chrono::Duration::days(today.weekday().num_days_from_monday() as i64);
    let week_start = dates_full
        .iter()
        .position(|d| *d >= week_start_date)
        .unwrap_or(0);

    // 最新一天的 24 小时分布
    let mut hourly = [0i64; 24];
    for log in logs {
        if log.log_type != 2 {
            continue;
        }
        if let Some(dt) = chrono::DateTime::from_timestamp(log.created_at, 0) {
            let dt = dt.with_timezone(&beijing_offset());
            if dt.date_naive() == max_date {
                hourly[dt.hour() as usize] += log_total_tokens(log);
            }
        }
    }
    let labels_day: Vec<String> = (0..24).map(|h| format!("'{}时'", h)).collect();
    let values_day: Vec<String> = hourly.iter().map(|v| v.to_string()).collect();
    let labels_day_js = labels_day.join(",");
    let values_day_js = values_day.join(",");

    let max_value = values_full
        .iter()
        .chain(values_day.iter())
        .filter_map(|v| v.parse::<i64>().ok())
        .max()
        .unwrap_or(1);
    let suggested_max = (max_value as f64 * 1.1) as i64;

    format!(
        r#"<div class="trend-chart">
            <div class="trend-header">
                <h3>趋势图</h3>
                <div class="trend-controls">
                    <button class="trend-btn active" data-range="all" onclick="updateTrend('all')">全部</button>
                    <button class="trend-btn" data-range="month" onclick="updateTrend('month')">月</button>
                    <button class="trend-btn" data-range="week" onclick="updateTrend('week')">周</button>
                    <button class="trend-btn" data-range="day" onclick="updateTrend('day')">日</button>
                </div>
            </div>
            <div class="trend-canvas-wrap">
                <canvas id="trendChart"></canvas>
            </div>
        </div>
        <script>
            (function() {{
                const labelsFull = [{labels_full_js}];
                const valuesFull = [{values_full_js}];
                const labelsDay = [{labels_day_js}];
                const valuesDay = [{values_day_js}];
                const ranges = {{
                    all: {{ start: 0, end: {total_len} }},
                    month: {{ start: {month_start}, end: {total_len} }},
                    week: {{ start: {week_start}, end: {total_len} }}
                }};

                const ctxTrend = document.getElementById('trendChart').getContext('2d');
                const gradient = ctxTrend.createLinearGradient(0, 0, 0, 280);
                gradient.addColorStop(0, 'rgba(37, 99, 235, 0.25)');
                gradient.addColorStop(1, 'rgba(37, 99, 235, 0.02)');

                const chart = new Chart(ctxTrend, {{
                    type: 'line',
                    data: {{
                        labels: labelsFull.slice(ranges.all.start, ranges.all.end),
                        datasets: [{{
                            label: '每日调用量',
                            data: valuesFull.slice(ranges.all.start, ranges.all.end),
                            borderColor: '#2563eb',
                            backgroundColor: gradient,
                            fill: true,
                            tension: 0.4,
                            pointRadius: 3,
                            pointHoverRadius: 5,
                            pointBackgroundColor: '#ffffff',
                            pointBorderColor: '#2563eb',
                            pointBorderWidth: 2,
                            borderWidth: 2
                        }}]
                    }},
                    options: {{
                        responsive: true,
                        maintainAspectRatio: false,
                        layout: {{ padding: {{ bottom: 10 }} }},
                        plugins: {{
                            legend: {{ display: false }},
                            tooltip: {{
                                callbacks: {{
                                    label: function(context) {{
                                        let v = context.raw;
                                        if (v >= 1000000000) return (v/1000000000).toFixed(2) + 'B';
                                        if (v >= 1000000) return (v/1000000).toFixed(2) + 'M';
                                        if (v >= 1000) return (v/1000).toFixed(2) + 'K';
                                        return v.toLocaleString();
                                    }}
                                }}
                            }}
                        }},
                        scales: {{
                            y: {{
                                beginAtZero: true,
                                suggestedMax: {suggested_max},
                                grid: {{ color: 'rgba(0,0,0,0.05)' }},
                                ticks: {{
                                    callback: function(value) {{
                                        if (value >= 1000000000) return (value/1000000000).toFixed(1) + 'B';
                                        if (value >= 1000000) return (value/1000000).toFixed(1) + 'M';
                                        if (value >= 1000) return (value/1000).toFixed(1) + 'K';
                                        return value;
                                    }}
                                }}
                            }},
                            x: {{
                                grid: {{ display: false }},
                                ticks: {{ maxRotation: 0, autoSkip: true, maxTicksLimit: 6, padding: 4 }}
                            }}
                        }}
                    }}
                }});

                window.updateTrend = function(range) {{
                    if (range === 'day') {{
                        chart.data.labels = labelsDay;
                        chart.data.datasets[0].data = valuesDay;
                        chart.data.datasets[0].label = '每小时调用量';
                        chart.options.scales.x.ticks.maxTicksLimit = 24;
                    }} else {{
                        const r = ranges[range] || ranges.all;
                        chart.data.labels = labelsFull.slice(r.start, r.end);
                        chart.data.datasets[0].data = valuesFull.slice(r.start, r.end);
                        chart.data.datasets[0].label = '每日调用量';
                        chart.options.scales.x.ticks.maxTicksLimit = 6;
                    }}
                    const visibleValues = chart.data.datasets[0].data;
                    const visibleMax = Math.max.apply(null, visibleValues);
                    chart.options.scales.y.suggestedMax = Math.max(1, Math.ceil(visibleMax * 1.1));
                    chart.update();
                    document.querySelectorAll('.trend-btn').forEach(function(btn) {{
                        btn.classList.toggle('active', btn.dataset.range === range);
                    }});
                }};
            }})();
        </script>"#
    )
}

pub fn generate_report_html(
    total: &TokenSummary,
    by_model: &BTreeMap<String, TokenSummary>,
    logs: &[LogItem],
    base_url: &str,
) -> String {
    let total_input = fmt_num(total.input);
    let total_output = fmt_num(total.output);
    let total_cache_read = fmt_num(total.cache_read);
    let total_cache_write = fmt_num(total.cache_write);
    let total_all = fmt_num(total.total);
    let total_human = fmt_human(total.total);

    // 取合计 Top 30 的模型用于柱状图
    let mut models: Vec<_> = by_model.iter().collect();
    models.sort_by(|a, b| b.1.total.cmp(&a.1.total));
    models.truncate(30);

    let labels: Vec<String> = models
        .iter()
        .map(|(m, _)| serde_json::to_string(m).unwrap_or_else(|_| format!("\"{}\"", m)))
        .collect();
    let inputs: Vec<String> = models.iter().map(|(_, s)| s.input.to_string()).collect();
    let outputs: Vec<String> = models.iter().map(|(_, s)| s.output.to_string()).collect();
    let cache_reads: Vec<String> = models.iter().map(|(_, s)| s.cache_read.to_string()).collect();
    let cache_writes: Vec<String> = models.iter().map(|(_, s)| s.cache_write.to_string()).collect();

    let labels_js = labels.join(",");
    let inputs_js = inputs.join(",");
    let outputs_js = outputs.join(",");
    let cache_reads_js = cache_reads.join(",");
    let cache_writes_js = cache_writes.join(",");

    let daily = daily_totals(logs);
    let stats_html = generate_stats_html(&daily);
    let heatmap_html = generate_heatmap_html(&daily, &stats_html);
    let trend_html = generate_trend_html(&daily, logs);

    let table_rows: String = models
        .iter()
        .map(|(model, s)| {
            format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                escape_html(model),
                s.requests,
                fmt_num(s.input),
                fmt_num(s.output),
                fmt_num(s.cache_read),
                fmt_num(s.cache_write),
                fmt_num(s.total)
            )
        })
        .collect();

    format!(
        r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Token使用报告</title>
    <script src="https://cdn.jsdelivr.net/npm/chart.js"></script>
    <style>
        body {{ font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif; margin: 0; padding: 24px; background: #f5f7fa; color: #333; }}
        .container {{ max-width: 1200px; margin: 0 auto; }}
        h1 {{ margin-bottom: 8px; }}
        .subtitle {{ color: #666; margin-bottom: 24px; }}
        .cards {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 16px; margin-bottom: 32px; }}
        .card {{ background: #fff; border-radius: 12px; padding: 20px; box-shadow: 0 2px 8px rgba(0,0,0,0.06); }}
        .card .label {{ font-size: 14px; color: #888; margin-bottom: 8px; }}
        .card .value {{ font-size: 24px; font-weight: 600; color: #222; }}
        .card .human {{ font-size: 13px; color: #999; margin-top: 4px; }}
        .chart-wrap {{ background: #fff; border-radius: 12px; padding: 24px; box-shadow: 0 2px 8px rgba(0,0,0,0.06); margin-bottom: 32px; }}
        table {{ width: 100%; border-collapse: collapse; background: #fff; border-radius: 12px; overflow: hidden; box-shadow: 0 2px 8px rgba(0,0,0,0.06); }}
        th, td {{ padding: 12px 16px; text-align: right; border-bottom: 1px solid #f0f0f0; }}
        th {{ background: #fafafa; font-weight: 600; color: #555; }}
        td:first-child, th:first-child {{ text-align: left; }}
        tr:hover {{ background: #f9fafb; }}
        .trend-heatmap {{ display: flex; gap: 24px; align-items: stretch; margin-bottom: 32px; height: 320px; }}
        .trend-chart {{ flex: 0 0 calc(40% - 12px); min-width: 0; background: #fff; border-radius: 12px; padding: 24px; box-shadow: 0 2px 8px rgba(0,0,0,0.06); display: flex; flex-direction: column; box-sizing: border-box; }}
        .trend-header {{ display: flex; justify-content: space-between; align-items: center; margin-bottom: 16px; }}
        .trend-header h3 {{ margin: 0; font-size: 16px; }}
        .trend-controls {{ display: flex; gap: 6px; }}
        .trend-btn {{ border: 1px solid #e5e7eb; background: #fff; color: #555; padding: 4px 10px; border-radius: 6px; font-size: 12px; cursor: pointer; line-height: 1.2; }}
        .trend-btn:hover {{ background: #f3f4f6; }}
        .trend-btn.active {{ background: #2563eb; color: #fff; border-color: #2563eb; }}
        .trend-canvas-wrap {{ flex: 1; min-height: 0; position: relative; }}
        .trend-canvas-wrap canvas {{ position: absolute; top: 0; left: 0; width: 100% !important; height: 100% !important; }}
        .heatmap-side {{ flex: 0 0 calc(60% - 12px); min-width: 0; height: 100%; }}
        .heatmap-wrap {{ background: #fff; border-radius: 12px; padding: 20px; box-shadow: 0 2px 8px rgba(0,0,0,0.06); height: 100%; box-sizing: border-box; display: flex; flex-direction: column; }}
        .heatmap-header {{ display: flex; align-items: center; min-height: 28px; margin-bottom: 12px; }}
        .heatmap-header h3 {{ margin: 0; font-size: 14px; font-weight: 600; color: #222; }}
        .heatmap-content {{ flex: 1; min-height: 0; display: flex; gap: 16px; }}
        .heatmap-left {{ flex: 4; min-width: 0; display: flex; flex-direction: column; justify-content: flex-start; }}
        .heatmap-body {{ flex: 1; min-height: 0; overflow-x: auto; overflow-y: hidden; display: flex; justify-content: flex-start; padding-right: 4px; scrollbar-width: none; -ms-overflow-style: none; }}
        .heatmap-body::-webkit-scrollbar {{ display: none; }}
        .heatmap-grid {{ display: grid; gap: 4px; grid-template-rows: auto repeat(7, 15px); align-content: start; margin-top: 40px; }}
        .heatmap-grid .cell {{ width: 15px; height: 15px; border-radius: 3px; transition: transform 0.1s ease; cursor: pointer; }}
        .heatmap-grid .cell:hover {{ transform: scale(1.35); box-shadow: 0 0 0 1px rgba(0,0,0,0.1); z-index: 1; }}
        .heatmap-grid .day-label {{ font-size: 11px; line-height: 1; color: #888; text-align: right; padding-right: 8px; align-self: center; min-width: 26px; white-space: nowrap; }}
        .heatmap-grid .month-label {{ font-size: 11px; line-height: 1; color: #888; align-self: end; padding-left: 2px; white-space: nowrap; }}
        .heatmap-legend {{ display: flex; align-items: center; justify-content: flex-start; gap: 4px; margin-top: 6px; margin-bottom: 10px; padding-left: 36px; font-size: 11px; color: #888; }}
        .heatmap-legend .legend-cell {{ width: 12px; height: 12px; border-radius: 2px; }}
        .heatmap-stats {{ flex: 0 0 103px; min-width: 0; align-self: stretch; display: flex; flex-direction: column; gap: 8px; }}
        .stat-card {{ flex: 1; min-height: 0; background: #f3f4f6; border-radius: 8px; padding: 6px 8px; display: flex; flex-direction: column; justify-content: center; align-items: center; min-width: 0; }}
        .stat-card .stat-value {{ font-size: 16px; font-weight: 600; color: #222; line-height: 1.2; text-align: center; }}
        .stat-card .stat-label {{ font-size: 11px; color: #888; margin-top: 2px; text-align: center; }}
        .stat-card .stat-detail {{ display: none; font-size: 10px; color: #aaa; margin-top: 2px; text-align: center; }}
        .stat-card:hover .stat-detail {{ display: block; }}
        @media (max-width: 900px) {{
            .trend-heatmap {{ flex-direction: column; height: auto; }}
            .heatmap-content {{ flex-direction: column; }}
            .heatmap-stats {{ flex-direction: row; flex-wrap: wrap; min-width: 0; }}
            .stat-card {{ flex: 1 1 120px; }}
        }}
    </style>
</head>
<body>
    <div class="container">
        <h1>Token使用报告</h1>
        <div class="subtitle">来源：{base_url}</div>
        <div class="subtitle">生成时间：{time}</div>

        <div class="cards">
            <div class="card">
                <div class="label">总请求数</div>
                <div class="value">{requests}</div>
            </div>
            <div class="card">
                <div class="label">输入 tokens</div>
                <div class="value">{total_input}</div>
            </div>
            <div class="card">
                <div class="label">输出 tokens</div>
                <div class="value">{total_output}</div>
            </div>
            <div class="card">
                <div class="label">缓存读 tokens</div>
                <div class="value">{total_cache_read}</div>
            </div>
            <div class="card">
                <div class="label">缓存写 tokens</div>
                <div class="value">{total_cache_write}</div>
            </div>
            <div class="card">
                <div class="label">合计 tokens</div>
                <div class="value">{total_human}</div>
                <div class="human">{total_all}</div>
            </div>
        </div>

        <div class="trend-heatmap">
            {trend_html}
            <div class="heatmap-side">
                {heatmap_html}
            </div>
        </div>

        <div class="chart-wrap">
            <canvas id="modelChart"></canvas>
        </div>

        <table>
            <thead>
                <tr>
                    <th>模型</th>
                    <th>请求数</th>
                    <th>输入</th>
                    <th>输出</th>
                    <th>缓存读</th>
                    <th>缓存写</th>
                    <th>合计</th>
                </tr>
            </thead>
            <tbody>
                {table_rows}
            </tbody>
        </table>
    </div>

    <script>
        const ctx = document.getElementById('modelChart').getContext('2d');
        new Chart(ctx, {{
            type: 'bar',
            data: {{
                labels: [{labels_js}],
                datasets: [
                    {{ label: '输入', data: [{inputs_js}], backgroundColor: 'rgba(54, 162, 235, 0.7)' }},
                    {{ label: '输出', data: [{outputs_js}], backgroundColor: 'rgba(75, 192, 192, 0.7)' }},
                    {{ label: '缓存读', data: [{cache_reads_js}], backgroundColor: 'rgba(255, 206, 86, 0.7)' }},
                    {{ label: '缓存写', data: [{cache_writes_js}], backgroundColor: 'rgba(255, 99, 132, 0.7)' }}
                ]
            }},
            options: {{
                responsive: true,
                plugins: {{
                    title: {{ display: true, text: '各模型 Token 使用量 Top 30' }},
                    tooltip: {{ mode: 'index', intersect: false }}
                }},
                scales: {{
                    x: {{ stacked: true }},
                    y: {{ stacked: true, beginAtZero: true }}
                }}
            }}
        }});
    </script>
</body>
</html>"#,
        base_url = base_url,
        time = chrono::Utc::now().with_timezone(&beijing_offset()).format("%Y-%m-%d %H:%M:%S"),
        requests = total.requests,
        total_input = total_input,
        total_output = total_output,
        total_cache_read = total_cache_read,
        total_cache_write = total_cache_write,
        total_all = total_all,
        total_human = total_human,
        labels_js = labels_js,
        inputs_js = inputs_js,
        outputs_js = outputs_js,
        cache_reads_js = cache_reads_js,
        cache_writes_js = cache_writes_js,
        table_rows = table_rows,
    )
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

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn build_and_open(cfg: &crate::config::Config, logs: &[LogItem]) -> anyhow::Result<()> {
    let (total, by_model) = aggregate(logs);
    let html = generate_report_html(&total, &by_model, logs, &cfg.base_url);

    let report_path = std::path::Path::new(&cfg.db_path)
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("report.html");

    std::fs::write(&report_path, html)?;
    println!("报告已生成：{}", report_path.display());
    webbrowser::open(report_path.to_str().unwrap_or("report.html"))?;
    Ok(())
}
