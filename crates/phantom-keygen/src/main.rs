use std::env;
use std::io::{self, Write};

use phantom_core::auth::generate_license_for_hwid;

fn main() {
    let args: Vec<String> = env::args().collect();

    println!("========================================");
    println!(" PHANTOM OS - GENERADOR DE LICENCIAS    ");
    println!("========================================");

    let hwid = if args.len() > 1 {
        args[1].trim().to_uppercase()
    } else {
        print!("Pega el HWID del cliente: ");
        let _ = io::stdout().flush();
        let mut input = String::new();
        if io::stdin().read_line(&mut input).is_err() {
            return;
        }
        input.trim().to_uppercase()
    };

    if hwid.is_empty() {
        eprintln!("Error: el HWID no puede estar vacio.");
        std::process::exit(1);
    }

    let key = generate_license_for_hwid(&hwid);
    println!("\n[+] Llave generada exitosamente para HWID: {hwid}");
    println!("[+] LLAVE: {key}\n");
    println!("Copia esta llave y enviasela al cliente. Solo funcionara en su PC.");

    if args.len() <= 1 {
        print!("Presiona Enter para salir...");
        let _ = io::stdout().flush();
        let mut dummy = String::new();
        let _ = io::stdin().read_line(&mut dummy);
    }
}
