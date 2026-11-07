// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Golden-vector tests. The Python and WebAssembly bindings check the same
//! `vectors/*.json` cases, so all three implementations give the same answers.

use golden_vectors::{Outcome, f64_arg, i64_arg};
use serde_json::{Value, json};
use signal_core as sc;
use std::error::Error;

type Res = Result<Value, Box<dyn Error>>;

/// Argument `i` as a whole number of type `T`; out-of-range values (a negative
/// count, say) are rejected, as the Python and JavaScript bindings reject them.
fn int<T: TryFrom<i64>>(args: &[Value], i: usize) -> Result<T, Box<dyn Error>>
where
    T::Error: Error + 'static,
{
    Ok(T::try_from(i64_arg(args, i))?)
}

fn floats(args: &[Value], i: usize) -> Vec<f64> {
    let items = args[i].as_array().expect("an array of numbers");
    items
        .iter()
        .map(|v| v.as_f64().expect("a number"))
        .collect()
}

fn bytes(args: &[Value], i: usize) -> Result<Vec<u8>, Box<dyn Error>> {
    let items = args[i].as_array().expect("an array of bytes");
    items
        .iter()
        .map(|v| Ok(u8::try_from(v.as_i64().expect("an integer"))?))
        .collect()
}

/// Runs the crate's function `name`; `None` if there is no such function.
fn call(name: &str, a: &[Value]) -> Option<Res> {
    let x = |i| f64_arg(a, i);
    let v = |i| floats(a, i);
    let run = |f: &dyn Fn() -> Res| Some(f());
    match name {
        "n_samples" => run(&|| Ok(json!(sc::n_samples(x(0), int(a, 1)?)?))),
        "osc" => run(&|| Ok(json!(sc::osc(x(0), x(1), int(a, 2)?, x(3))?))),
        "osc_sweep" => run(&|| Ok(json!(sc::osc_sweep(&v(0), int(a, 1)?, x(2))?))),
        "additive" => run(&|| {
            let ratios = (!a[4].is_null()).then(|| v(4));
            Ok(json!(sc::additive(
                x(0),
                x(1),
                &v(2),
                int(a, 3)?,
                ratios.as_deref()
            )?))
        }),
        "adsr" => run(&|| {
            Ok(json!(sc::adsr(
                int(a, 0)?,
                int(a, 1)?,
                x(2),
                x(3),
                x(4),
                x(5)
            )?))
        }),
        "exp_decay" => run(&|| Ok(json!(sc::exp_decay(int(a, 0)?, x(1), int(a, 2)?)?))),
        "fade" => run(&|| Ok(json!(sc::fade(&v(0), int(a, 1)?, x(2), x(3), int(a, 4)?)?))),
        "white_noise" => run(&|| Ok(json!(sc::white_noise(int(a, 0)?, int(a, 1)?)?))),
        "tpdf_noise" => run(&|| Ok(json!(sc::tpdf_noise(int(a, 0)?, int(a, 1)?)?))),
        "gaussian_noise" => run(&|| Ok(json!(sc::gaussian_noise(int(a, 0)?, int(a, 1)?)?))),
        "pink_noise" => run(&|| {
            Ok(json!(sc::pink_noise(
                x(0),
                int(a, 1)?,
                int(a, 2)?,
                int(a, 3)?
            )?))
        }),
        "box_length" => run(&|| Ok(json!(sc::box_length(x(0), int(a, 1)?)?))),
        "box_first_null_hz" => run(&|| Ok(json!(sc::box_first_null_hz(x(0), int(a, 1)?)?))),
        "box_lowpass" => run(&|| {
            Ok(json!(sc::box_lowpass(
                &v(0),
                int(a, 1)?,
                x(2),
                int(a, 3)?,
                int(a, 4)?
            )?))
        }),
        "highpass" => run(&|| Ok(json!(sc::highpass(&v(0), int(a, 1)?, x(2), int(a, 3)?)?))),
        "impulse_response" => {
            run(&|| Ok(json!(sc::impulse_response(x(0), int(a, 1)?, int(a, 2)?)?)))
        }
        "reverb" => run(&|| {
            Ok(json!(sc::reverb(
                &v(0),
                int(a, 1)?,
                x(2),
                x(3),
                int(a, 4)?,
                int(a, 5)?
            )?))
        }),
        "pan" => run(&|| Ok(json!(sc::pan(&v(0), x(1))?))),
        "mix_into" => run(&|| {
            let mut buf = v(0);
            sc::mix_into(&mut buf, &v(1), int(a, 2)?, x(3), x(4), int(a, 5)?)?;
            Ok(json!(buf))
        }),
        "write_wav" => run(&|| {
            Ok(json!(sc::write_wav(
                &v(0),
                int(a, 1)?,
                int(a, 2)?,
                int(a, 3)?
            )?))
        }),
        "read_wav" => run(&|| {
            let wav = sc::read_wav(&bytes(a, 0)?)?;
            Ok(json!([wav.samples, wav.channels, wav.sample_rate]))
        }),
        _ => None,
    }
}

/// Maps each vector's `fn` name to this crate's implementation. Tuples and
/// structs become JSON arrays, as they become lists in Python and arrays in
/// JavaScript.
fn dispatch(name: &str, args: &[Value]) -> Outcome {
    call(name, args).map_or_else(|| Outcome::unknown(name, args), Outcome::from)
}

#[test]
fn golden_vectors() {
    golden_vectors::check_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/vectors"), dispatch);
}
