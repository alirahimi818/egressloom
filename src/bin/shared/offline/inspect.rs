use super::bounded;
use egressloom::{
    offline::{Engine, RecordSchema, DEFAULT_POLICY},
    Denial,
};
use std::{ffi::OsString, fs::File, io};

fn config(path: &OsString) -> Result<String, Denial> {
    bounded(File::open(path).map_err(|_| Denial::Configuration)?).map_err(|_| Denial::Configuration)
}

pub(super) fn run(args: &[OsString]) -> Result<String, Denial> {
    let (schema, options) = match args {
        [cmd, flag, path, rest @ ..] if cmd == "inspect-record" && flag == "--schema" => {
            (Some(RecordSchema::new(&config(path)?)?), rest)
        }
        [cmd, rest @ ..] if cmd == "inspect" => (None, rest),
        _ => return Err(Denial::Configuration),
    };
    let engine = match options {
        [] => Engine::new(DEFAULT_POLICY)?,
        [flag, path] if flag == "--policy" => Engine::new(&config(path)?)?,
        _ => return Err(Denial::Configuration),
    };
    let input = bounded(io::stdin().lock())?;
    let (doc, _vault) = match schema {
        Some(schema) => engine.process_record(&input, &schema)?,
        None => engine.process(&input)?,
    };
    Ok(doc.into_value().to_string())
}
