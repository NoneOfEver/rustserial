use serialport::SerialPort;
use std::time::Duration;
use std::thread;
use std::io::Write;
use crossbeam_channel::Sender;

pub fn send_serial(port: &mut dyn SerialPort, data: &str) -> std::io::Result<()> {
    port.write_all(data.as_bytes())?;
    port.write_all(b"\n")?; // 自动换行
    port.flush()?;
    Ok(())
}

/// 尝试打开串口
pub fn open_serial(port_name: &str, baud_rate: u32) -> Result<Box<dyn SerialPort>, String> {
    match serialport::new(port_name, baud_rate)
        .timeout(Duration::from_millis(500))
        .open()
    {
        Ok(port) => {
            println!("✅ 串口 {} 打开成功，波特率 {}!", port_name, baud_rate);
            Ok(port)
        }
        Err(e) => {
            eprintln!("❌ 无法打开串口 {}: {}", port_name, e);
            Err(format!("{}", e))
        }
    }
}

/// 启动串口读取线程（忽略 timeout 错误）
pub fn start_serial_reader(port: Box<dyn SerialPort>, tx: Sender<String>) {
    thread::spawn(move || {
        let mut port = port;
        let mut buf: [u8; 1024] = [0; 1024];

        loop {
            match port.read(&mut buf) {
                Ok(n) if n > 0 => {
                    // 转成 String 并去掉不可打印字符
                    if let Ok(s) = std::str::from_utf8(&buf[..n]) {
                        let line = s.trim().to_string();
                        if !line.is_empty() {
                            let _ = tx.send(line);
                        }
                    }
                }
                Ok(_) => {} // 没有数据，忽略
                Err(ref e) if e.kind() == std::io::ErrorKind::TimedOut => {
                    // 超时错误，忽略即可，继续循环
                    continue;
                }
                Err(e) => {
                    eprintln!("串口读取错误: {}", e);
                    break;
                }
            }
            thread::sleep(Duration::from_millis(10)); // 防止 CPU 占用过高
        }
    });
}