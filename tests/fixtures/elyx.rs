// A standalone test double compiled with rustc, never installed as an application binary.
use std::{
    fs,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [command, file, rest @ ..] = args.as_slice() else {
        panic!("missing args");
    };
    assert_eq!(
        Path::new(file),
        std::env::current_dir().unwrap().join("pickup.elyx")
    );
    let path = match command.as_str() {
        "project-config" => {
            assert!(rest.is_empty());
            "config.fixture.json"
        }
        "diagnostics" => {
            assert!(rest.is_empty());
            println!(r#"{{"summary":{{"errors":0,"warnings":1}}}}"#);
            return ExitCode::from(1);
        }
        "tree" => {
            assert_eq!(rest, ["--ref", "pickup", "--depth", "full"]);
            "tree.fixture.json"
        }
        "css" => {
            assert_eq!(rest, ["--ref", "pickup", "--format", "json"]);
            "css.fixture.json"
        }
        "render" => {
            assert_eq!(rest, ["--ref", "pickup", "-o", "-"]);
            "pickup.png"
        }
        _ => panic!("unexpected command {command}"),
    };
    io::stdout().write_all(&fs::read(path).unwrap()).unwrap();
    ExitCode::SUCCESS
}
