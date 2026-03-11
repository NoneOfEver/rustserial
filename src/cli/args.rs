// src/cli/args.rs
use clap::Parser;

/// rustserial - 跨平台串口调试工具
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
pub struct Args {
    /// 串口名称 (如 COM3 或 /dev/ttyUSB0)
    #[arg(short, long)]
    pub port: String,

    /// 波特率
    #[arg(short, long, default_value_t = 115200)]
    pub baud: u32,

    /// 是否显示时间戳
    #[arg(long, default_value_t = false)]
    pub timestamp: bool,
}

impl Args {
    pub fn parse_args() -> Self {
        Args::parse()
    }
}