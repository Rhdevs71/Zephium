use std::path::PathBuf;

use basunanda_agent_host::{AgentHost, DenyAllApprover, LoopbackTransport, Transport};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut data_dir = PathBuf::from("basunanda-agent-host-data");
    let mut port: u16 = 0;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--data-dir" => {
                i += 1;
                data_dir = PathBuf::from(args.get(i).cloned().unwrap_or_default());
            }
            "--port" => {
                i += 1;
                port = args.get(i).and_then(|v| v.parse().ok()).unwrap_or(0);
            }
            _ => {}
        }
        i += 1;
    }
    let mut host = AgentHost::open(data_dir, Box::new(DenyAllApprover))
        .expect("failed to open agent host data dir");
    let code = host.begin_pairing();
    let mut transport = LoopbackTransport::bind(port).expect("failed to bind loopback");
    println!(
        "basunanda-agent-host listening on {} pairing_code={code}",
        transport.listener.local_addr().unwrap()
    );
    transport.serve(&mut host).expect("transport failed");
}
