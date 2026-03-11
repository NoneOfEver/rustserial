use chrono::Local;
use ratatui::widgets::Wrap;
use ratatui::{
    backend::CrosstermBackend,
    Terminal,
    widgets::{Block, Borders, Paragraph},
    layout::{Layout, Constraint, Direction},
    style::{Style, Color},
};
use crossterm::{
    event::{self, Event, KeyCode},
    terminal::{enable_raw_mode, disable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    execute,
};
use std::io::{stdout, Result}; // ✅ 使用 std::io::Result
pub struct Tui {
    pub port: String,
    pub baud: u32,
    pub timestamp: bool,
    pub lines: Vec<String>,         // RX / TX 日志
    pub input: String,              // 当前输入
    pub filter: Option<String>,    
    pub max_lines: usize,
}

impl Tui {
    pub fn new(port: String, baud: u32, timestamp: bool) -> Self {
        Self {
            port,
            baud,
            timestamp,
            lines: Vec::new(),
            input: String::new(),
            filter: None,
            max_lines: 100,
        }
    }

    pub fn run(
        &mut self,
        rx: crossbeam_channel::Receiver<String>,
        tx_send: crossbeam_channel::Sender<String>,
    ) -> std::io::Result<()> {
        enable_raw_mode()?;
        let mut stdout = stdout();
        execute!(stdout, EnterAlternateScreen)?;
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;

        loop {
            // 更新接收的串口数据
            while let Ok(line) = rx.try_recv() {
                let entry = if self.timestamp {
                    format!("[{}] < {}", Local::now().format("%H:%M:%S"), line)
                } else {
                    format!("< {}", line)
                };
                
                // ✅ 过滤关键字
                if let Some(ref kw) = self.filter {
                    if entry.contains(kw) {
                        self.lines.push(entry);
                    }
                } else {
                    self.lines.push(entry);
                }
                
                if self.lines.len() > 100 { self.lines.remove(0); }
            }
            terminal.draw(|f| {
                let size = f.size();
                let chunks = Layout::default()
                    .direction(Direction::Vertical)
                    .margin(1)
                    .constraints([Constraint::Length(3), Constraint::Min(1), Constraint::Length(3)].as_ref())
                    .split(size);

                // Info
                let info = Paragraph::new(format!(
                    "Port: {} | Baud: {} | Timestamp: {}",
                    self.port, self.baud, self.timestamp
                ))
                .block(Block::default().borders(Borders::ALL).title("Info"))
                .style(Style::default().fg(Color::Yellow));
                f.render_widget(info, chunks[0]);

                let max_lines = chunks[1].height as usize - 2; // 留边框
                let start = if self.lines.len() > max_lines {
                    self.lines.len() - max_lines
                } else { 0 };
                let visible_lines = &self.lines[start..];

                // RX/TX 日志
                
                let data = Paragraph::new(visible_lines.join("\n"))
                    .block(Block::default().borders(Borders::ALL).title("RX/TX"))
                    .style(Style::default().fg(Color::White))
                    .wrap(Wrap { trim: true });
                f.render_widget(data, chunks[1]);

                // 输入框
                let input = Paragraph::new(self.input.as_ref())
                    .block(Block::default().borders(Borders::ALL).title("Input"));
                f.render_widget(input, chunks[2]);
            })?;

            // 处理键盘事件
            if event::poll(std::time::Duration::from_millis(50))? {
                if let Event::Key(key) = event::read()? {
                    match key.code {
                        KeyCode::Char(c) => self.input.push(c),
                        KeyCode::Backspace => { self.input.pop(); },
                        KeyCode::Enter => {
                            if !self.input.is_empty() {
                                let msg = self.input.clone();
                                let _ = tx_send.send(msg.clone()); // 发送到串口
                                
                                // 日志显示发送
                                let entry = if self.timestamp {
                                    format!("[{}] > {}", Local::now().format("%H:%M:%S"), msg)
                                } else {
                                    format!("> {}", msg)
                                };
                                self.lines.push(entry);
                                if self.lines.len() > self.max_lines {
                                    self.lines.remove(0);
                                }
                                self.input.clear();
                            }
                        },
                        KeyCode::Esc | KeyCode::Char('q') => break,
                        _ => {}
                    }
                }
            }
        }

        disable_raw_mode()?;
        execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
        Ok(())
    }
}