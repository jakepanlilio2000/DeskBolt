fn main() {
    if std::env::args().nth(1).as_deref() != Some("--call-home") {
        println!("Quick Support --call-home <relay:port|viewer://ip:port> --session-code <invitation>");
        return;
    }
    std::process::exit(deskbolt_server_lib::cli_main());
}
