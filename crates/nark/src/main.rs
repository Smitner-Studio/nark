//! Nark: press a key, drag over what you mean, write, press Enter. There is no network code in
//! here; what leaves the app goes to the clipboard, or to the agent the owner picks.

mod app;
mod button;
mod capture;
mod clients;
mod film;
mod finish;
mod grip;
mod guard;
mod hotkey;
mod layer;
mod letters;
mod log;
mod look;
mod motion;
mod note;
mod outside;
mod paint;
mod practice;
mod scripts;
mod selftest;
mod sign;
mod teller;
mod ticker;
mod walk;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let main = objc2::MainThreadMarker::new().expect("a program begins on its main thread");
    let words: Vec<_> = args.iter().map(|arg| arg.to_str().unwrap_or("")).collect();
    match words[..] {
        [] => app::run(main),
        ["--version"] => println!("{}", app::version()),
        // For the self-test alone, which wants to see that a hanging one is ended.
        ["--hang"] => selftest::hang(),
        ["--film", scene, _] => {
            if let Err(wrong) = film::run(scene, args[2].as_ref(), main) {
                eprintln!("film: WRONG, {wrong}");
                return ExitCode::FAILURE;
            }
        }
        ["--selftest", _, _] => {
            return match selftest::run(args[1].as_ref(), args[2].as_ref(), main) {
                Ok(said) => {
                    println!("selftest: ok, {said}");
                    ExitCode::SUCCESS
                }
                Err(wrong) => {
                    eprintln!("selftest: WRONG, {wrong}");
                    ExitCode::FAILURE
                }
            };
        }
        _ => {
            eprintln!("usage: nark [--version | --selftest FILE.png OUT/ | --film SCENE FILE.png]");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
