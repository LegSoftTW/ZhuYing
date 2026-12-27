//! 用法：datagen <lexicon.txt> <bigrams.txt> <english.txt> <輸出的 zhuying.dat>

use std::{env, fs, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let [_, lexicon, bigrams, english, out] = args.as_slice() else {
        eprintln!("用法：datagen <lexicon.txt> <bigrams.txt> <english.txt> <zhuying.dat>");
        return ExitCode::FAILURE;
    };
    let read = |path: &String| fs::read_to_string(path).map_err(|e| format!("{path}：{e}"));
    let result = read(lexicon)
        .and_then(|l| Ok((l, read(bigrams)?, read(english)?)))
        .and_then(|(l, b, e)| zhuying_core::compile::compile(&l, &b, &e))
        .and_then(|bytes| fs::write(out, bytes).map_err(|e| e.to_string()));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
