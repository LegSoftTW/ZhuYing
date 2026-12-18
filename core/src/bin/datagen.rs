//! 用法：datagen <lexicon.txt> <english.txt> <輸出的 zhuying.dat>

use std::{env, fs, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let [_, lexicon, english, out] = args.as_slice() else {
        eprintln!("用法：datagen <lexicon.txt> <english.txt> <zhuying.dat>");
        return ExitCode::FAILURE;
    };
    let result = fs::read_to_string(lexicon)
        .and_then(|l| Ok((l, fs::read_to_string(english)?)))
        .map_err(|e| e.to_string())
        .and_then(|(l, e)| zhuying_core::compile::compile(&l, &e))
        .and_then(|bytes| fs::write(out, bytes).map_err(|e| e.to_string()));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
