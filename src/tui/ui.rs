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
    event::{self, Event, KeyCode, KeyModifiers},
    terminal::{enable_raw_mode, disable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    execute,
};
use std::io::stdout;

pub struct Tui {
    pub port: String,
    pub baud: u32,
    pub timestamp: bool,
    pub lines: Vec<String>,         // RX / TX 日志
    pub input: String,              // 当前输入
    pub filter: Option<String>,
    pub max_lines: usize,
    pub filter_input: String,
    pub scroll: usize,
    pub auto_scroll: bool,
    pub mode: Mode,
}

pub enum Mode {
    Normal,
    Filter,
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
            filter_input: String::new(),
            scroll: 0,
            auto_scroll: true,
            mode: Mode::Normal,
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
            // 估算中间可见行数：减去边距、info 与 input 区高度和内部边框
            let visible_count = (terminal.size()?.height.saturating_sub(10) as usize).max(1);

            // 如果开启自动滚动，则保持在底部
            if self.auto_scroll {
                let available = self.lines.len();
                if available > visible_count { self.scroll = available.saturating_sub(visible_count); } else { self.scroll = 0; }
            }

            // 接收串口数据
            while let Ok(line) = rx.try_recv() {
                let entry = if self.timestamp {
                    format!("[{}] < {}", Local::now().format("%H:%M:%S"), line)
                } else {
                    format!("< {}", line)
                };

                // 过滤
                if let Some(ref kw) = self.filter {
                    if entry.contains(kw) { self.lines.push(entry); }
                } else {
                    self.lines.push(entry);
                }

                // 限制缓存大小
                while self.lines.len() > self.max_lines { self.lines.remove(0); }

                // 接收到新数据并且处于自动滚动时，滚到底部
                if self.auto_scroll {
                    let available = self.lines.len();
                    if available > visible_count { self.scroll = available.saturating_sub(visible_count); } else { self.scroll = 0; }
                } else {
                    // 保证 scroll 不越界
                    let available = self.lines.len();
                    if available <= visible_count { self.scroll = 0; }
                    else if self.scroll > available.saturating_sub(visible_count) { self.scroll = available.saturating_sub(visible_count); }
                }
            }

            // 绘制界面
            terminal.draw(|f| {
                let size = f.size();
                let chunks = Layout::default()
                    .direction(Direction::Vertical)
                    .margin(1)
                    .constraints([Constraint::Length(3), Constraint::Min(1), Constraint::Length(3)].as_ref())
                    .split(size);

                let info = Paragraph::new(format!(
                    "Port: {} | Baud: {} | Timestamp: {} | Filter: {} | Mode: {} | AutoScroll: {}",
                    self.port,
                    self.baud,
                    self.timestamp,
                    self.filter.as_ref().map(|s| s.as_str()).unwrap_or("-"),
                    match self.mode { Mode::Normal => "Normal", Mode::Filter => "Filter" },
                    if self.auto_scroll { "On" } else { "Off" }
                ))
                .block(Block::default().borders(Borders::ALL).title("Info"))
                .style(Style::default().fg(Color::Yellow));
                f.render_widget(info, chunks[0]);

                let max_lines = visible_count;
                let available = self.lines.len();
                let start = if available > max_lines { self.scroll.min(available - max_lines) } else { 0 };
                let end = if available > start { (start + max_lines).min(available) } else { 0 };
                let visible_lines = if start < end { &self.lines[start..end] } else { &[] };

                let data = Paragraph::new(visible_lines.join("\n"))
                    .block(Block::default().borders(Borders::ALL).title("RX/TX"))
                    .style(Style::default().fg(Color::White))
                    .wrap(Wrap { trim: true });
                f.render_widget(data, chunks[1]);

                // 输入框（显示常规输入）
                let input = Paragraph::new(self.input.as_ref())
                    .block(Block::default().borders(Borders::ALL).title("Input"));
                f.render_widget(input, chunks[2]);
            })?;

            // 处理键盘事件
            if event::poll(std::time::Duration::from_millis(50))? {
                if let Event::Key(key) = event::read()? {
                    // 优先处理 Ctrl+<key> 组合为命令
                    if key.modifiers.contains(KeyModifiers::CONTROL) {
                        match key.code {
                            KeyCode::Char('a') => {
                                // Ctrl+A 切换自动滚动
                                self.auto_scroll = !self.auto_scroll;
                                let sys = format!("[system] AutoScroll: {}", if self.auto_scroll { "On" } else { "Off" });
                                self.lines.push(sys);
                                while self.lines.len() > self.max_lines { self.lines.remove(0); }
                                if self.auto_scroll {
                                    let available = self.lines.len();
                                    if available > visible_count { self.scroll = available - visible_count; } else { self.scroll = 0; }
                                }
                            }
                            KeyCode::Char('f') => {
                                // Ctrl+F 进入过滤模式
                                self.mode = Mode::Filter;
                                self.filter_input = self.filter.clone().unwrap_or_default();
                            }
                            KeyCode::Char('q') => break,
                            _ => {}
                        }
                    } else {
                        match key.code {
                            KeyCode::Backspace => {
                                match self.mode {
                                    Mode::Filter => { self.filter_input.pop(); }
                                    Mode::Normal => { self.input.pop(); }
                                }
                            }
                            KeyCode::Enter => {
                                match self.mode {
                                    Mode::Filter => {
                                        if self.filter_input.is_empty() { self.filter = None; }
                                        else { self.filter = Some(self.filter_input.clone()); }
                                        self.mode = Mode::Normal;
                                        // 保持当前 auto_scroll 状态，不强制开启。
                                        if self.auto_scroll {
                                            let available = self.lines.len();
                                            if available > visible_count { self.scroll = available - visible_count; } else { self.scroll = 0; }
                                        }
                                    }
                                    Mode::Normal => {
                                        if !self.input.is_empty() {
                                            let msg = self.input.clone();
                                            let _ = tx_send.send(msg.clone());
                                            let entry = if self.timestamp {
                                                format!("[{}] > {}", Local::now().format("%H:%M:%S"), msg)
                                            } else { format!("> {}", msg) };
                                            self.lines.push(entry);
                                            while self.lines.len() > self.max_lines { self.lines.remove(0); }
                                            self.input.clear();
                                            // 不在发送后强制开启 auto_scroll，保留用户设置；若已开启则滚到底部
                                            if self.auto_scroll {
                                                let available = self.lines.len();
                                                if available > visible_count { self.scroll = available - visible_count; } else { self.scroll = 0; }
                                            }
                                        }
                                    }
                                }
                            }
                            KeyCode::Esc => {
                                match self.mode {
                                    Mode::Filter => { self.mode = Mode::Normal; }
                                    Mode::Normal => break,
                                }
                            }
                            KeyCode::Up => { if self.scroll > 0 { self.scroll -= 1; } self.auto_scroll = false; }
                            KeyCode::Down => {
                                let available = self.lines.len();
                                if available > visible_count {
                                    let max_scroll = available - visible_count;
                                    if self.scroll < max_scroll { self.scroll += 1; }
                                }
                                if self.scroll == (self.lines.len().saturating_sub(visible_count)) { self.auto_scroll = true; }
                            }
                            KeyCode::PageUp => { let step = visible_count.max(1); if self.scroll > step { self.scroll -= step; } else { self.scroll = 0; } self.auto_scroll = false; }
                            KeyCode::PageDown => { let step = visible_count.max(1); let available = self.lines.len(); if available > visible_count { let max_scroll = available - visible_count; self.scroll = (self.scroll + step).min(max_scroll); } if self.scroll == (self.lines.len().saturating_sub(visible_count)) { self.auto_scroll = true; } }
                            KeyCode::End => { let available = self.lines.len(); if available > visible_count { self.scroll = available - visible_count; } else { self.scroll = 0; } self.auto_scroll = true; }
                            KeyCode::Home => { self.scroll = 0; self.auto_scroll = false; }
                            KeyCode::Char(c) => { match self.mode { Mode::Filter => self.filter_input.push(c), Mode::Normal => self.input.push(c), } }
                            _ => {}
                        }
                    }
                }
            }

            // loop end
        }

        // restore terminal
        // unreachable in normal flow because of loop break handling, but keep for completeness
        // (these lines won't run because loop is infinite until break)
        // disable_raw_mode() and leave screen are done after returning Ok
        // however keep them here to satisfy cleanup in case run returns early
        // (we'll never reach this point normally)
        //
        // disable_raw_mode(); execute!(terminal.backend_mut(), LeaveAlternateScreen);

        // NOTE: place these after loop when breaking
        disable_raw_mode()?;
        execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
        Ok(())
    }
}
