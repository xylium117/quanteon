//! Report generation

use crate::analytics::{
    attribution::AttributionResult, drawdown::DrawdownAnalysis, returns::ReturnsAnalysis,
    risk::RiskMetrics, trades::TradeAnalysis,
};
use chrono::Utc;
use std::collections::HashMap;

pub fn generate_report(result: &crate::analytics::AnalyticsResult) -> String {
    let mut report = String::new();

    report.push_str(&format!("# Backtest Performance Report\n\n"));
    report.push_str(&format!(
        "Generated: {}\n\n",
        Utc::now().format("%Y-%m-%d %H:%M:%S UTC")
    ));

    report.push_str(&format!("## Summary\n"));
    report.push_str(&format!("{}", result.summary()));
    report.push_str("\n\n");

    report.push_str(&format!("## Returns Analysis\n"));
    report.push_str(&format_returns(&result.returns));
    report.push_str("\n");

    report.push_str(&format!("## Risk Metrics\n"));
    report.push_str(&format_risk(&result.risk));
    report.push_str("\n");

    report.push_str(&format!("## Drawdown Analysis\n"));
    report.push_str(&format_drawdown(&result.drawdown));
    report.push_str("\n");

    report.push_str(&format!("## Trade Analysis\n"));
    report.push_str(&format_trades(&result.trades));
    report.push_str("\n");

    if let Some(attribution) = &result.attribution {
        report.push_str(&format!("## Performance Attribution\n"));
        report.push_str(&format_attribution(attribution));
        report.push_str("\n");
    }

    report.push_str(&format!("## Monthly Returns\n"));
    report.push_str(&format_monthly(&result.monthly_returns));
    report.push_str("\n");

    report.push_str(&format!("## Yearly Returns\n"));
    report.push_str(&format_yearly(&result.yearly_returns));

    report
}

fn format_returns(r: &ReturnsAnalysis) -> String {
    format!(
        "Total Return: {:.2}%\n\
        Annualized Return: {:.2}%\n\
        CAGR: {:.2}%\n\
        Volatility: {:.2}%\n\
        Annualized Volatility: {:.2}%\n\
        Skewness: {:.4}\n\
        Kurtosis (excess): {:.4}\n\
        Best Day: {:.2}%\n\
        Worst Day: {:.2}%\n\
        Positive Days: {}\n\
        Negative Days: {}\n\
        Flat Days: {}\n\
        Avg Positive Return: {:.4}%\n\
        Avg Negative Return: {:.4}%\n",
        r.total_return * 100.0,
        r.annualized_return * 100.0,
        r.cagr * 100.0,
        r.volatility * 100.0,
        r.annualized_volatility * 100.0,
        r.skewness,
        r.kurtosis,
        r.best_day * 100.0,
        r.worst_day * 100.0,
        r.positive_days,
        r.negative_days,
        r.flat_days,
        r.avg_positive_return * 100.0,
        r.avg_negative_return * 100.0,
    )
}

fn format_risk(r: &RiskMetrics) -> String {
    format!(
        "Sharpe Ratio: {:.4}\n\
        Sortino Ratio: {:.4}\n\
        Calmar Ratio: {:.4}\n\
        Omega Ratio: {:.4}\n\
        Kappa Ratio: {:.4}\n\
        Gain-to-Pain Ratio: {:.4}\n\
        Tail Ratio: {:.4}\n\
        Upside Potential Ratio: {:.4}\n\
        Downside Risk: {:.2}%\n\
        Ulcer Index: {:.4}\n\
        Martin Ratio (UPI): {:.4}\n\
        Burke Ratio: {:.4}\n\
        Sterling Ratio: {:.4}\n\
        VaR (95%): {:.2}%\n\
        VaR (99%): {:.2}%\n\
        Expected Shortfall (95%): {:.2}%\n\
        Expected Shortfall (99%): {:.2}%\n\
        Max Drawdown: {:.2}%\n\
        Recovery Factor: {:.4}\n\
        Risk-Adjusted Return: {:.4}\n",
        r.sharpe_ratio,
        r.sortino_ratio,
        r.calmar_ratio,
        r.omega_ratio,
        r.kappa_ratio,
        r.gain_to_pain_ratio,
        r.tail_ratio,
        r.upside_potential_ratio,
        r.downside_risk * 100.0,
        r.ulcer_index,
        r.martin_ratio,
        r.burke_ratio,
        r.sterling_ratio,
        r.value_at_risk_95 * 100.0,
        r.value_at_risk_99 * 100.0,
        r.expected_shortfall_95 * 100.0,
        r.expected_shortfall_99 * 100.0,
        r.max_drawdown * 100.0,
        r.recovery_factor,
        r.risk_adjusted_return,
    )
}

fn format_drawdown(d: &DrawdownAnalysis) -> String {
    format!(
        "Max Drawdown: {:.2}%\n\
        Max Drawdown Duration: {} days\n\
        Max Drawdown Start: {}\n\
        Max Drawdown End: {}\n\
        Average Drawdown: {:.2}%\n\
        Average Drawdown Duration: {} days\n\
        Number of Drawdown Periods: {}\n\
        Current Drawdown: {:.2}%\n\
        Time to Recovery: {} days\n",
        d.max_drawdown * 100.0,
        d.max_drawdown_duration.num_days(),
        d.max_drawdown_start.format("%Y-%m-%d"),
        d.max_drawdown_end.format("%Y-%m-%d"),
        d.avg_drawdown * 100.0,
        d.avg_drawdown_duration.num_days(),
        d.drawdown_periods,
        d.current_drawdown * 100.0,
        d.time_to_recovery.num_days(),
    )
}

fn format_trades(t: &TradeAnalysis) -> String {
    format!(
        "Total Trades: {}\n\
        Winning Trades: {}\n\
        Losing Trades: {}\n\
        Flat Trades: {}\n\
        Win Rate: {:.2}%\n\
        Loss Rate: {:.2}%\n\
        Average Win: {:.2}\n\
        Average Loss: {:.2}\n\
        Largest Win: {:.2}\n\
        Largest Loss: {:.2}\n\
        Profit Factor: {:.2}\n\
        Expectancy: {:.2}\n\
        Avg Trade Duration: {} days\n\
        Max Consecutive Wins: {}\n\
        Max Consecutive Losses: {}\n\
        Total Commission: {:.2}\n\
        Total Slippage: {:.2}\n\
        Gross Profit: {:.2}\n\
        Gross Loss: {:.2}\n\
        Net Profit: {:.2}\n\
        Avg R-Multiple: {:.2}\n",
        t.total_trades,
        t.winning_trades,
        t.losing_trades,
        t.flat_trades,
        t.win_rate * 100.0,
        t.loss_rate * 100.0,
        t.avg_win,
        t.avg_loss,
        t.largest_win,
        t.largest_loss,
        t.profit_factor,
        t.expectancy,
        t.avg_trade_duration.num_days(),
        t.max_consecutive_wins,
        t.max_consecutive_losses,
        t.total_commission,
        t.total_slippage,
        t.gross_profit,
        t.gross_loss,
        t.net_profit,
        t.avg_r_multiple,
    )
}

fn format_attribution(a: &AttributionResult) -> String {
    format!(
        "Total Return: {:.2}%\n\
        Benchmark Return: {:.2}%\n\
        Active Return: {:.2}%\n\
        Allocation Effect: {:.2}%\n\
        Selection Effect: {:.2}%\n\
        Interaction Effect: {:.2}%\n\
        Timing Effect: {:.2}%\n\
        R-Squared: {:.4}\n",
        a.total_return * 100.0,
        a.benchmark_return * 100.0,
        a.active_return * 100.0,
        a.allocation_effect * 100.0,
        a.selection_effect * 100.0,
        a.interaction_effect * 100.0,
        a.timing_effect * 100.0,
        a.factor_attribution.r_squared,
    )
}

fn format_monthly(monthly: &HashMap<String, f64>) -> String {
    if monthly.is_empty() {
        return "No monthly data\n".to_string();
    }

    let mut sorted: Vec<_> = monthly.iter().collect();
    sorted.sort_by_key(|(k, _)| *k);

    let mut out = String::new();
    out.push_str("| Month | Return |\n");
    out.push_str("|-------|--------|\n");
    for (month, ret) in sorted {
        out.push_str(&format!("| {} | {:.2}% |\n", month, ret * 100.0));
    }
    out
}

fn format_yearly(yearly: &HashMap<i32, f64>) -> String {
    if yearly.is_empty() {
        return "No yearly data\n".to_string();
    }

    let mut sorted: Vec<_> = yearly.iter().collect();
    sorted.sort_by_key(|(y, _)| *y);

    let mut out = String::new();
    out.push_str("| Year | Return |\n");
    out.push_str("|------|--------|\n");
    for (year, ret) in sorted {
        out.push_str(&format!("| {} | {:.2}% |\n", year, ret * 100.0));
    }
    out
}

/// Generate HTML report
pub fn generate_html_report(result: &crate::analytics::AnalyticsResult) -> String {
    let mut html = String::new();

    html.push_str(r#"<!DOCTYPE html>
<html>
<head>
    <title>Backtest Performance Report</title>
    <style>
        body { font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; margin: 40px; line-height: 1.6; color: #333; }
        h1 { color: #1a1a2e; border-bottom: 3px solid #16213e; padding-bottom: 10px; }
        h2 { color: #16213e; margin-top: 40px; }
        h3 { color: #0f3460; }
        table { border-collapse: collapse; width: 100%; max-width: 800px; margin: 20px 0; }
        th, td { border: 1px solid #ddd; padding: 12px; text-align: left; }
        th { background-color: #1a1a2e; color: white; }
        tr:nth-child(even) { background-color: #f2f2f2; }
        .metric-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(250px, 1fr)); gap: 20px; margin: 20px 0; }
        .metric-card { background: #f8f9fa; border-radius: 8px; padding: 20px; border-left: 4px solid #16213e; }
        .metric-value { font-size: 2em; font-weight: bold; color: #16213e; }
        .metric-label { color: #666; font-size: 0.9em; }
        .positive { color: #27ae60; }
        .negative { color: #e74c3c; }
        .section { margin: 30px 0; padding: 20px; background: #fafafa; border-radius: 8px; }
        pre { background: #f4f4f4; padding: 15px; border-radius: 5px; overflow-x: auto; }
    </style>
</head>
<body>
"#);

    html.push_str(&format!("<h1>Backtest Performance Report</h1>"));
    html.push_str(&format!(
        "<p>Generated: {}</p>",
        Utc::now().format("%Y-%m-%d %H:%M:%S UTC")
    ));

    // Summary metrics grid
    html.push_str("<div class='metric-grid'>");
    add_metric_card(
        &mut html,
        "Total Return",
        result.returns.total_return * 100.0,
        "%",
    );
    add_metric_card(
        &mut html,
        "Annualized Return",
        result.returns.annualized_return * 100.0,
        "%",
    );
    add_metric_card(&mut html, "Sharpe Ratio", result.risk.sharpe_ratio, "");
    add_metric_card(
        &mut html,
        "Max Drawdown",
        result.drawdown.max_drawdown * 100.0,
        "%",
    );
    add_metric_card(&mut html, "Win Rate", result.trades.win_rate * 100.0, "%");
    add_metric_card(&mut html, "Profit Factor", result.trades.profit_factor, "");
    html.push_str("</div>");

    // Sections
    html.push_str(&section(
        "Returns Analysis",
        &format_returns_html(&result.returns),
    ));
    html.push_str(&section("Risk Metrics", &format_risk_html(&result.risk)));
    html.push_str(&section(
        "Drawdown Analysis",
        &format_drawdown_html(&result.drawdown),
    ));
    html.push_str(&section(
        "Trade Analysis",
        &format_trades_html(&result.trades),
    ));

    if let Some(attribution) = &result.attribution {
        html.push_str(&section(
            "Performance Attribution",
            &format_attribution_html(attribution),
        ));
    }

    html.push_str(&section(
        "Monthly Returns",
        &format_monthly_html(&result.monthly_returns),
    ));
    html.push_str(&section(
        "Yearly Returns",
        &format_yearly_html(&result.yearly_returns),
    ));

    html.push_str("</body></html>");
    html
}

fn add_metric_card(html: &mut String, label: &str, value: f64, unit: &str) {
    let class = if value >= 0.0 { "positive" } else { "negative" };
    html.push_str(&format!(
        "<div class='metric-card'><div class='metric-label'>{}</div><div class='metric-value {}'>{:.2}{}</div></div>",
        label, class, value.abs(), unit
    ));
}

fn section(title: &str, content: &str) -> String {
    format!("<div class='section'><h2>{}</h2>{}</div>", title, content)
}

fn format_returns_html(r: &ReturnsAnalysis) -> String {
    format!(
        r#"<table><tr><th>Metric</th><th>Value</th></tr>
        <tr><td>Total Return</td><td>{:.2}%</td></tr>
        <tr><td>Annualized Return</td><td>{:.2}%</td></tr>
        <tr><td>CAGR</td><td>{:.2}%</td></tr>
        <tr><td>Volatility</td><td>{:.2}%</td></tr>
        <tr><td>Annualized Volatility</td><td>{:.2}%</td></tr>
        <tr><td>Skewness</td><td>{:.4}</td></tr>
        <tr><td>Kurtosis (excess)</td><td>{:.4}</td></tr>
        <tr><td>Best Day</td><td>{:.2}%</td></tr>
        <tr><td>Worst Day</td><td>{:.2}%</td></tr>
        <tr><td>Positive Days</td><td>{}</td></tr>
        <tr><td>Negative Days</td><td>{}</td></tr>
        <tr><td>Flat Days</td><td>{}</td></tr>
        <tr><td>Avg Positive Return</td><td>{:.4}%</td></tr>
        <tr><td>Avg Negative Return</td><td>{:.4}%</td></tr>
        </table>"#,
        r.total_return * 100.0,
        r.annualized_return * 100.0,
        r.cagr * 100.0,
        r.volatility * 100.0,
        r.annualized_volatility * 100.0,
        r.skewness,
        r.kurtosis,
        r.best_day * 100.0,
        r.worst_day * 100.0,
        r.positive_days,
        r.negative_days,
        r.flat_days,
        r.avg_positive_return * 100.0,
        r.avg_negative_return * 100.0,
    )
}

fn format_risk_html(r: &RiskMetrics) -> String {
    format!(
        r#"<table><tr><th>Metric</th><th>Value</th></tr>
        <tr><td>Sharpe Ratio</td><td>{:.4}</td></tr>
        <tr><td>Sortino Ratio</td><td>{:.4}</td></tr>
        <tr><td>Calmar Ratio</td><td>{:.4}</td></tr>
        <tr><td>Omega Ratio</td><td>{:.4}</td></tr>
        <tr><td>Kappa Ratio</td><td>{:.4}</td></tr>
        <tr><td>Gain-to-Pain Ratio</td><td>{:.4}</td></tr>
        <tr><td>Tail Ratio</td><td>{:.4}</td></tr>
        <tr><td>Upside Potential Ratio</td><td>{:.4}</td></tr>
        <tr><td>Downside Risk</td><td>{:.2}%</td></tr>
        <tr><td>Ulcer Index</td><td>{:.4}</td></tr>
        <tr><td>Martin Ratio (UPI)</td><td>{:.4}</td></tr>
        <tr><td>Burke Ratio</td><td>{:.4}</td></tr>
        <tr><td>Sterling Ratio</td><td>{:.4}</td></tr>
        <tr><td>VaR (95%)</td><td>{:.2}%</td></tr>
        <tr><td>VaR (99%)</td><td>{:.2}%</td></tr>
        <tr><td>Expected Shortfall (95%)</td><td>{:.2}%</td></tr>
        <tr><td>Expected Shortfall (99%)</td><td>{:.2}%</td></tr>
        <tr><td>Max Drawdown</td><td>{:.2}%</td></tr>
        <tr><td>Recovery Factor</td><td>{:.4}</td></tr>
        <tr><td>Risk-Adjusted Return</td><td>{:.4}</td></tr>
        </table>"#,
        r.sharpe_ratio,
        r.sortino_ratio,
        r.calmar_ratio,
        r.omega_ratio,
        r.kappa_ratio,
        r.gain_to_pain_ratio,
        r.tail_ratio,
        r.upside_potential_ratio,
        r.downside_risk * 100.0,
        r.ulcer_index,
        r.martin_ratio,
        r.burke_ratio,
        r.sterling_ratio,
        r.value_at_risk_95 * 100.0,
        r.value_at_risk_99 * 100.0,
        r.expected_shortfall_95 * 100.0,
        r.expected_shortfall_99 * 100.0,
        r.max_drawdown * 100.0,
        r.recovery_factor,
        r.risk_adjusted_return,
    )
}

fn format_drawdown_html(d: &DrawdownAnalysis) -> String {
    format!(
        r#"<table><tr><th>Metric</th><th>Value</th></tr>
        <tr><td>Max Drawdown</td><td>{:.2}%</td></tr>
        <tr><td>Max Drawdown Duration</td><td>{} days</td></tr>
        <tr><td>Max Drawdown Start</td><td>{}</td></tr>
        <tr><td>Max Drawdown End</td><td>{}</td></tr>
        <tr><td>Average Drawdown</td><td>{:.2}%</td></tr>
        <tr><td>Average Drawdown Duration</td><td>{} days</td></tr>
        <tr><td>Number of Drawdown Periods</td><td>{}</td></tr>
        <tr><td>Current Drawdown</td><td>{:.2}%</td></tr>
        <tr><td>Time to Recovery</td><td>{} days</td></tr>
        </table>"#,
        d.max_drawdown * 100.0,
        d.max_drawdown_duration.num_days(),
        d.max_drawdown_start.format("%Y-%m-%d"),
        d.max_drawdown_end.format("%Y-%m-%d"),
        d.avg_drawdown * 100.0,
        d.avg_drawdown_duration.num_days(),
        d.drawdown_periods,
        d.current_drawdown * 100.0,
        d.time_to_recovery.num_days(),
    )
}

fn format_trades_html(t: &TradeAnalysis) -> String {
    format!(
        r#"<table><tr><th>Metric</th><th>Value</th></tr>
        <tr><td>Total Trades</td><td>{}</td></tr>
        <tr><td>Winning Trades</td><td>{}</td></tr>
        <tr><td>Losing Trades</td><td>{}</td></tr>
        <tr><td>Flat Trades</td><td>{}</td></tr>
        <tr><td>Win Rate</td><td>{:.2}%</td></tr>
        <tr><td>Loss Rate</td><td>{:.2}%</td></tr>
        <tr><td>Average Win</td><td>{:.2}</td></tr>
        <tr><td>Average Loss</td><td>{:.2}</td></tr>
        <tr><td>Largest Win</td><td>{:.2}</td></tr>
        <tr><td>Largest Loss</td><td>{:.2}</td></tr>
        <tr><td>Profit Factor</td><td>{:.2}</td></tr>
        <tr><td>Expectancy</td><td>{:.2}</td></tr>
        <tr><td>Avg Trade Duration</td><td>{} days</td></tr>
        <tr><td>Max Consecutive Wins</td><td>{}</td></tr>
        <tr><td>Max Consecutive Losses</td><td>{}</td></tr>
        <tr><td>Total Commission</td><td>{:.2}</td></tr>
        <tr><td>Total Slippage</td><td>{:.2}</td></tr>
        <tr><td>Gross Profit</td><td>{:.2}</td></tr>
        <tr><td>Gross Loss</td><td>{:.2}</td></tr>
        <tr><td>Net Profit</td><td>{:.2}</td></tr>
        <tr><td>Avg R-Multiple</td><td>{:.2}</td></tr>
        </table>"#,
        t.total_trades,
        t.winning_trades,
        t.losing_trades,
        t.flat_trades,
        t.win_rate * 100.0,
        t.loss_rate * 100.0,
        t.avg_win,
        t.avg_loss,
        t.largest_win,
        t.largest_loss,
        t.profit_factor,
        t.expectancy,
        t.avg_trade_duration.num_days(),
        t.max_consecutive_wins,
        t.max_consecutive_losses,
        t.total_commission,
        t.total_slippage,
        t.gross_profit,
        t.gross_loss,
        t.net_profit,
        t.avg_r_multiple,
    )
}

fn format_attribution_html(a: &AttributionResult) -> String {
    format!(
        r#"<table><tr><th>Metric</th><th>Value</th></tr>
        <tr><td>Total Return</td><td>{:.2}%</td></tr>
        <tr><td>Benchmark Return</td><td>{:.2}%</td></tr>
        <tr><td>Active Return</td><td>{:.2}%</td></tr>
        <tr><td>Allocation Effect</td><td>{:.2}%</td></tr>
        <tr><td>Selection Effect</td><td>{:.2}%</td></tr>
        <tr><td>Interaction Effect</td><td>{:.2}%</td></tr>
        <tr><td>Timing Effect</td><td>{:.2}%</td></tr>
        <tr><td>R-Squared</td><td>{:.4}</td></tr>
        </table>"#,
        a.total_return * 100.0,
        a.benchmark_return * 100.0,
        a.active_return * 100.0,
        a.allocation_effect * 100.0,
        a.selection_effect * 100.0,
        a.interaction_effect * 100.0,
        a.timing_effect * 100.0,
        a.factor_attribution.r_squared,
    )
}

fn format_monthly_html(monthly: &HashMap<String, f64>) -> String {
    if monthly.is_empty() {
        return "<p>No monthly data</p>".to_string();
    }

    let mut sorted: Vec<_> = monthly.iter().collect();
    sorted.sort_by_key(|(k, _)| *k);

    let mut html = String::new();
    html.push_str("<table><tr><th>Month</th><th>Return</th></tr>");
    for (month, ret) in sorted {
        let class = if *ret >= 0.0 { "positive" } else { "negative" };
        html.push_str(&format!(
            "<tr><td>{}</td><td class='{}'>{:.2}%</td></tr>",
            month,
            class,
            ret * 100.0
        ));
    }
    html.push_str("</table>");
    html
}

fn format_yearly_html(yearly: &HashMap<i32, f64>) -> String {
    if yearly.is_empty() {
        return "<p>No yearly data</p>".to_string();
    }

    let mut sorted: Vec<_> = yearly.iter().collect();
    sorted.sort_by_key(|(y, _)| *y);

    let mut html = String::new();
    html.push_str("<table><tr><th>Year</th><th>Return</th></tr>");
    for (year, ret) in sorted {
        let class = if *ret >= 0.0 { "positive" } else { "negative" };
        html.push_str(&format!(
            "<tr><td>{}</td><td class='{}'>{:.2}%</td></tr>",
            year,
            class,
            ret * 100.0
        ));
    }
    html.push_str("</table>");
    html
}

/// Export to JSON
pub fn export_json(result: &crate::analytics::AnalyticsResult) -> String {
    serde_json::to_string_pretty(result).unwrap_or_default()
}

/// Export to CSV (summary only)
pub fn export_csv(result: &crate::analytics::AnalyticsResult) -> String {
    let mut csv = String::new();
    csv.push_str("Metric,Value\n");
    csv.push_str(&format!(
        "Total Return,{:.4}\n",
        result.returns.total_return
    ));
    csv.push_str(&format!(
        "Annualized Return,{:.4}\n",
        result.returns.annualized_return
    ));
    csv.push_str(&format!("Volatility,{:.4}\n", result.returns.volatility));
    csv.push_str(&format!("Sharpe Ratio,{:.4}\n", result.risk.sharpe_ratio));
    csv.push_str(&format!("Sortino Ratio,{:.4}\n", result.risk.sortino_ratio));
    csv.push_str(&format!("Calmar Ratio,{:.4}\n", result.risk.calmar_ratio));
    csv.push_str(&format!(
        "Max Drawdown,{:.4}\n",
        result.drawdown.max_drawdown
    ));
    csv.push_str(&format!("Win Rate,{:.4}\n", result.trades.win_rate));
    csv.push_str(&format!(
        "Profit Factor,{:.4}\n",
        result.trades.profit_factor
    ));
    csv.push_str(&format!("Total Trades,{}\n", result.trades.total_trades));
    csv.push_str(&format!("Net Profit,{:.2}\n", result.trades.net_profit));
    csv
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::state::BacktestState;
    use crate::types::EquityPoint;
    use chrono::Utc;

    #[test]
    fn test_generate_report() {
        let mut state = BacktestState::new();
        let mut equity = 1_000_000.0;
        for i in 0..100 {
            equity *= 1.0005;
            state.equity_curve.push(EquityPoint {
                timestamp: Utc::now() + chrono::Duration::days(i),
                equity,
                cash: 0.0,
                positions_value: equity,
                leverage: 1.0,
            });
        }

        let engine = crate::analytics::AnalyticsEngine::default();
        let result = engine.compute(&state);

        let report = generate_report(&result);
        assert!(report.contains("Total Return"));
        assert!(report.contains("Sharpe Ratio"));
        assert!(report.contains("Max Drawdown"));
    }

    #[test]
    fn test_generate_html_report() {
        let mut state = BacktestState::new();
        let mut equity = 1_000_000.0;
        for i in 0..100 {
            equity *= 1.0005;
            state.equity_curve.push(EquityPoint {
                timestamp: Utc::now() + chrono::Duration::days(i),
                equity,
                cash: 0.0,
                positions_value: equity,
                leverage: 1.0,
            });
        }

        let engine = crate::analytics::AnalyticsEngine::default();
        let result = engine.compute(&state);

        let html = generate_html_report(&result);
        assert!(html.contains("<html>"));
        assert!(html.contains("Total Return"));
        assert!(html.contains("metric-grid"));
    }

    #[test]
    fn test_export_json() {
        let mut state = BacktestState::new();
        let mut equity = 1_000_000.0;
        for i in 0..50 {
            equity *= 1.0005;
            state.equity_curve.push(EquityPoint {
                timestamp: Utc::now() + chrono::Duration::days(i),
                equity,
                cash: 0.0,
                positions_value: equity,
                leverage: 1.0,
            });
        }

        let engine = crate::analytics::AnalyticsEngine::default();
        let result = engine.compute(&state);

        let json = export_json(&result);
        assert!(json.contains("total_return"));
        assert!(json.contains("sharpe_ratio"));
    }

    #[test]
    fn test_export_csv() {
        let mut state = BacktestState::new();
        let mut equity = 1_000_000.0;
        for i in 0..50 {
            equity *= 1.0005;
            state.equity_curve.push(EquityPoint {
                timestamp: Utc::now() + chrono::Duration::days(i),
                equity,
                cash: 0.0,
                positions_value: equity,
                leverage: 1.0,
            });
        }

        let engine = crate::analytics::AnalyticsEngine::default();
        let result = engine.compute(&state);

        let csv = export_csv(&result);
        assert!(csv.contains("Total Return"));
        assert!(csv.contains("Sharpe Ratio"));
    }
}
