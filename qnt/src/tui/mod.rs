//! Interactive TUI Dashboard (ratatui + crossterm) with vim keybindings

use crate::core::Context;
use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Row, Sparkline, Table, Tabs},
    Terminal,
};
use std::io;
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum TuiError {
    #[error("Terminal I/O error: {0}")]
    Io(#[from] io::Error),
}

pub struct Dashboard {
    layout_name: String,
    tab_index: usize,
    selected_row: usize,
}

impl Dashboard {
    pub fn new(layout_name: impl Into<String>) -> Self {
        let layout_name = layout_name.into();
        let tab_index = match layout_name.as_str() {
            "portfolio" => 0,
            "risk" => 2,
            "calibration" | "experiment" => 4,
            _ => 0,
        };
        Self {
            layout_name,
            tab_index,
            selected_row: 0,
        }
    }

    pub fn run(&mut self, ctx: &Context) -> crate::Result<()> {
        enable_raw_mode().map_err(TuiError::Io)?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen).map_err(TuiError::Io)?;
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend).map_err(TuiError::Io)?;

        let res = self.event_loop(&mut terminal, ctx);

        disable_raw_mode().map_err(TuiError::Io)?;
        execute!(terminal.backend_mut(), LeaveAlternateScreen).map_err(TuiError::Io)?;
        terminal.show_cursor().map_err(TuiError::Io)?;
        res
    }

    fn event_loop(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
        ctx: &Context,
    ) -> crate::Result<()> {
        let titles = ["Portfolio", "Positions & P&L", "Risk", "Backtest", "Experiments"];
        let equity = [100, 102, 101, 105, 108, 107, 112, 115, 114, 119, 123, 127];

        loop {
            terminal
                .draw(|f| {
                    let chunks = Layout::default()
                        .direction(Direction::Vertical)
                        .margin(1)
                        .constraints([
                            Constraint::Length(3),
                            Constraint::Min(10),
                            Constraint::Length(3),
                        ])
                        .split(f.area());

                    let tab_spans: Vec<Line> = titles
                        .iter()
                        .map(|t| Line::from(Span::styled(*t, Style::default().fg(Color::Cyan))))
                        .collect();
                    let tabs = Tabs::new(tab_spans)
                        .block(Block::default().borders(Borders::ALL).title(format!(
                            " Quanteon Dashboard [profile: {} | layout: {}] ",
                            ctx.config().active_profile,
                            self.layout_name
                        )))
                        .select(self.tab_index)
                        .highlight_style(
                            Style::default()
                                .fg(Color::Yellow)
                                .add_modifier(Modifier::BOLD),
                        );
                    f.render_widget(tabs, chunks[0]);

                    let body = Layout::default()
                        .direction(Direction::Horizontal)
                        .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
                        .split(chunks[1]);

                    let rows = vec![
                        Row::new(vec!["AAPL", "35.0%", "$189.40", "+12.4%"]),
                        Row::new(vec!["MSFT", "30.0%", "$421.10", "+15.1%"]),
                        Row::new(vec!["SPY", "20.0%", "$512.80", "+9.8%"]),
                        Row::new(vec!["BTC-USD", "15.0%", "$64,200", "+28.3%"]),
                    ];
                    let table = Table::new(
                        rows,
                        [
                            Constraint::Percentage(25),
                            Constraint::Percentage(25),
                            Constraint::Percentage(25),
                            Constraint::Percentage(25),
                        ],
                    )
                    .header(
                        Row::new(vec!["Symbol", "Weight", "Price", "Return"])
                            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                    )
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .title(format!(" {} (row {}) ", titles[self.tab_index], self.selected_row + 1)),
                    );
                    f.render_widget(table, body[0]);

                    let spark = Sparkline::default()
                        .block(Block::default().borders(Borders::ALL).title(" Equity Curve "))
                        .data(&equity)
                        .style(Style::default().fg(Color::Green));
                    f.render_widget(spark, body[1]);

                    let footer = Paragraph::new(
                        "Keybindings: [h/l or Tab] switch panel | [j/k] move row | [1-5] jump | [q] quit",
                    )
                    .block(Block::default().borders(Borders::ALL));
                    f.render_widget(footer, chunks[2]);
                })
                .map_err(TuiError::Io)?;

            if event::poll(Duration::from_millis(250)).map_err(TuiError::Io)? {
                if let Event::Key(key) = event::read().map_err(TuiError::Io)? {
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => break,
                        KeyCode::Tab | KeyCode::Char('l') | KeyCode::Right => {
                            self.tab_index = (self.tab_index + 1) % titles.len();
                        }
                        KeyCode::Char('h') | KeyCode::Left => {
                            self.tab_index = (self.tab_index + titles.len() - 1) % titles.len();
                        }
                        KeyCode::Char('j') | KeyCode::Down => {
                            self.selected_row = (self.selected_row + 1) % 4;
                        }
                        KeyCode::Char('k') | KeyCode::Up => {
                            self.selected_row = (self.selected_row + 3) % 4;
                        }
                        KeyCode::Char('1') => self.tab_index = 0,
                        KeyCode::Char('2') => self.tab_index = 1,
                        KeyCode::Char('3') => self.tab_index = 2,
                        KeyCode::Char('4') => self.tab_index = 3,
                        KeyCode::Char('5') => self.tab_index = 4,
                        _ => {}
                    }
                }
            }
        }
        Ok(())
    }
}
