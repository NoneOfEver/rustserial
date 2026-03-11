mod cli;
mod serial;
mod tui;

use cli::args::Args;
use tui::ui::Tui;
use std::io::Result; // ✅ 使用 std::io::Result
use serial::worker::{open_serial, start_serial_reader, send_serial};
use crossbeam_channel::unbounded;

fn main() -> std::io::Result<()> {
    let args = Args::parse_args();

    // 打开串口
    let mut port = match open_serial(&args.port, args.baud) {
        Ok(p) => p,
        Err(_) => return Ok(()),
    };

    let (tx_rx, rx_rx) = unbounded::<String>(); // 串口读取线程 -> TUI
    let (tx_send, rx_send) = unbounded::<String>(); // TUI -> 串口发送

    // 启动读取线程
    start_serial_reader(port.try_clone().unwrap(), tx_rx); // 克隆 port 给读取线程

    // 启动 TUI
    let mut tui = Tui::new(args.port, args.baud, args.timestamp);
    
    // 串口发送线程
    std::thread::spawn(move || {
        for line in rx_send {
            if let Err(e) = send_serial(&mut *port, &line) { // ✅ 加 * 解引用
                eprintln!("发送错误: {}", e);
            }
        }
    });

    tui.run(rx_rx, tx_send)?;

    Ok(())
}