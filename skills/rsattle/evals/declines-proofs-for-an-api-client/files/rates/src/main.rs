//! Prints what an amount is worth in other currencies: `rates EUR 100`

use serde::Deserialize;
use std::{collections::BTreeMap, env, process::ExitCode};

#[derive(Deserialize)]
struct Answer {
    base: String,
    rates: BTreeMap<String, f64>,
}

fn fetch(server: &str, base: &str) -> Result<Answer, String> {
    let response = minreq::get(format!("{server}/latest?base={base}"))
        .with_timeout(10)
        .send()
        .map_err(|e| format!("cannot reach {server}: {e}"))?;
    if response.status_code != 200 {
        return Err(format!("{server} answered {}", response.status_code));
    }
    response.json().map_err(|e| format!("cannot read the answer: {e}"))
}

fn table(answer: &Answer, amount: f64) -> String {
    let mut out = format!("{amount:.2} {} is\n", answer.base);
    for (currency, rate) in &answer.rates {
        out += &format!("{:>12.2} {currency}\n", amount * rate);
    }
    out
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let [base, amount] = args.as_slice() else {
        eprintln!("usage: rates <currency> <amount>");
        return ExitCode::from(2);
    };
    let Ok(amount) = amount.parse::<f64>() else {
        eprintln!("not a number: {amount}");
        return ExitCode::from(2);
    };
    let server = env::var("RATES_SERVER").unwrap_or("http://rates.example.com".into());
    match fetch(&server, base) {
        Ok(answer) => {
            print!("{}", table(&answer, amount));
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}
