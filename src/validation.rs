//! Typed request validation without a derive macro.
//!
//! Implement [`Validate`] for your request struct and call
//! `c.body_json_validated::<Signup>().await?` or
//! `c.validate(&value)?`. Failures become one 400 response listing
//! every field error: `{"error":"validation failed: name: is required; age: must be positive"}`.
//!
//! The `validator` crate was considered and not adopted: its derive
//! macro is heavy for a framework whose core promise is small,
//! readable APIs. A hand-written `validate()` next to the struct is
//! clearer for the common cases. Revisit if forms grow complex.

/// A type that can check itself and report field errors.
pub trait Validate {
    /// Return `(field, message)` pairs. Empty means valid.
    fn validate(&self) -> Vec<(String, String)>;
}

/// Push an error when `condition` is false.
pub fn check(errors: &mut Vec<(String, String)>, condition: bool, field: &str, message: &str) {
    if !condition {
        errors.push((field.to_string(), message.to_string()));
    }
}

/// Push an error when `value` is empty or all whitespace.
pub fn required(errors: &mut Vec<(String, String)>, field: &str, value: &str) {
    check(errors, !value.trim().is_empty(), field, "is required");
}

/// Push an error when `value` is shorter than `min` characters.
pub fn min_len(errors: &mut Vec<(String, String)>, field: &str, value: &str, min: usize) {
    check(
        errors,
        value.chars().count() >= min,
        field,
        &format!("must be at least {min} characters"),
    );
}

/// Convert validation errors into the framework error.
pub(crate) fn validation_error(errors: Vec<(String, String)>) -> Option<crate::Error> {
    if errors.is_empty() {
        return None;
    }
    let detail = errors
        .iter()
        .map(|(field, msg)| format!("{field}: {msg}"))
        .collect::<Vec<_>>()
        .join("; ");
    Some(crate::Error::bad_request(format!(
        "validation failed: {detail}"
    )))
}

impl crate::Context {
    /// Run [`Validate`] on a value, returning a 400 listing every
    /// field error when it fails.
    pub fn validate<T: Validate>(&self, value: &T) -> crate::Result<()> {
        match validation_error(value.validate()) {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    /// Parse the JSON body and validate it in one step.
    pub async fn body_json_validated<T>(&self) -> crate::Result<T>
    where
        T: serde::de::DeserializeOwned + Validate,
    {
        let value: T = self.body_json().await?;
        self.validate(&value)?;
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Signup {
        name: String,
        age: i32,
    }

    impl Validate for Signup {
        fn validate(&self) -> Vec<(String, String)> {
            let mut errors = Vec::new();
            required(&mut errors, "name", &self.name);
            check(&mut errors, self.age > 0, "age", "must be positive");
            errors
        }
    }

    #[test]
    fn collects_all_errors() {
        let errors = Signup {
            name: " ".into(),
            age: -1,
        }
        .validate();
        let err = validation_error(errors).unwrap();
        assert_eq!(err.status().as_u16(), 400);
        assert!(
            err.message().contains("name: is required"),
            "{}",
            err.message()
        );
        assert!(
            err.message().contains("age: must be positive"),
            "{}",
            err.message()
        );
    }

    #[test]
    fn valid_passes() {
        let errors = Signup {
            name: "ada".into(),
            age: 36,
        }
        .validate();
        assert!(validation_error(errors).is_none());
    }
}
