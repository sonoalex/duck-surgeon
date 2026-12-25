//! Projects must keep loading: parameter IDs, types and enum orders are frozen in
//! `compat/params.txt`. Adding parameters is fine; anything else needs a migration in
//! `Plugin::filter_state`. The file is written when missing; `DS_UPDATE_COMPAT=1 cargo test`
//! rewrites it.

#[cfg(test)]
mod tests {
    use crate::DuckParams;
    use nih_plug::prelude::*;

    fn describe(id: &str, ptr: ParamPtr) -> String {
        // SAFETY: the caller keeps the parameters alive.
        unsafe {
            match ptr {
                ParamPtr::FloatParam(_) => format!("{id} float"),
                ParamPtr::BoolParam(_) => format!("{id} bool"),
                ParamPtr::IntParam(_) => format!("{id} int 0..{}", ptr.step_count().unwrap_or(0)),
                ParamPtr::EnumParam(_) => {
                    let n = ptr.step_count().unwrap_or(0);
                    let names: Vec<String> = (0..=n)
                        .map(|i| ptr.normalized_value_to_string(i as f32 / n.max(1) as f32, false))
                        .collect();
                    format!("{id} enum {}", names.join(" | "))
                }
            }
        }
    }

    #[test]
    fn parameters_are_frozen() {
        let params = DuckParams::default();
        let now: Vec<String> = params
            .param_map()
            .into_iter()
            .map(|(id, ptr, _)| describe(&id, ptr))
            .collect();
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/compat/params.txt");
        let update = std::env::var_os("DS_UPDATE_COMPAT").is_some();
        if update || !std::path::Path::new(path).exists() {
            std::fs::write(path, now.join("\n") + "\n").unwrap();
        }
        for line in std::fs::read_to_string(path).unwrap().lines() {
            assert!(now.iter().any(|l| l == line), "changed or removed: {line}");
        }
    }

    /// What hosts show can be typed back in.
    #[test]
    fn values_round_trip_as_text() {
        let params = DuckParams::default();
        for (id, ptr, _) in params.param_map() {
            for v in [0.0, 0.3, 0.7, 1.0] {
                // SAFETY: `params` outlives the pointers.
                unsafe {
                    let text = ptr.normalized_value_to_string(v, true);
                    let back = ptr
                        .string_to_normalized_value(&text)
                        .unwrap_or_else(|| panic!("{id}: {text}"));
                    let again = ptr.normalized_value_to_string(back, true);
                    assert_eq!(text, again, "{id}");
                }
            }
        }
    }
}
