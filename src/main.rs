fn print_help() {
    println!("projects - A CLI tool for managing projects");
    println!();
    println!("USAGE:");
    println!("    projects [OPTIONS]");
    println!();
    println!("OPTIONS:");
    println!("    -h, --help    Print this help message");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.len() <= 1 || args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return;
    }

    // Unknown command
    eprintln!("Unknown command: {}", args[1]);
    eprintln!();
    print_help();
    std::process::exit(1);
}
