//! Small, dependency-free input validation helpers shared by services.

use crate::error::{AppError, AppResult};

/// Trim and require a non-empty string of at most `max` characters.
pub fn required_text(field: &str, value: &str, max: usize) -> AppResult<String> {
    let v = value.trim();
    if v.is_empty() {
        return Err(AppError::validation(format!("{field} must not be empty")));
    }
    if v.chars().count() > max {
        return Err(AppError::validation(format!("{field} must be at most {max} characters")));
    }
    Ok(v.to_string())
}

/// Trim an optional string; empty becomes `None`; enforce a maximum length.
pub fn optional_text(field: &str, value: Option<&str>, max: usize) -> AppResult<Option<String>> {
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) if v.chars().count() > max => {
            Err(AppError::validation(format!("{field} must be at most {max} characters")))
        }
        Some(v) => Ok(Some(v.to_string())),
    }
}

/// Upper-case machine code such as `G4` or `MATH`.
pub fn code(field: &str, value: &str) -> AppResult<String> {
    let v = value.trim().to_uppercase();
    let ok = !v.is_empty() && v.len() <= 50 && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if ok {
        Ok(v)
    } else {
        Err(AppError::validation(format!("{field} must be 1-50 characters: letters, digits, '_' or '-'")))
    }
}

pub fn email(value: &str) -> AppResult<String> {
    let v = value.trim().to_lowercase();
    let valid = v.len() <= 255
        && !v.contains(char::is_whitespace)
        && matches!(v.split_once('@'), Some((l, d))
            if !l.is_empty() && d.contains('.') && !d.starts_with('.') && !d.ends_with('.') && !d.contains('@'));
    if valid {
        Ok(v)
    } else {
        Err(AppError::validation("email address is not valid"))
    }
}

pub fn username(value: &str) -> AppResult<String> {
    let v = value.trim().to_lowercase();
    let ok = (3..=30).contains(&v.len()) && v.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if ok {
        Ok(v)
    } else {
        Err(AppError::validation("username must be 3-30 characters: letters, digits or underscore"))
    }
}

pub fn int_in_range(field: &str, value: i32, min: i32, max: i32) -> AppResult<i32> {
    if (min..=max).contains(&value) {
        Ok(value)
    } else {
        Err(AppError::validation(format!("{field} must be between {min} and {max}")))
    }
}

/// Clamp client-supplied pagination into safe bounds.
pub fn page(limit: Option<i32>, offset: Option<i32>, default_limit: i64, max_limit: i64) -> (i64, i64) {
    let limit = limit.map(i64::from).unwrap_or(default_limit).clamp(1, max_limit);
    let offset = offset.map(i64::from).unwrap_or(0).max(0);
    (limit, offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emails() {
        assert_eq!(email("  Sam@Example.COM ").unwrap(), "sam@example.com");
        for bad in ["", "no-at", "@x.com", "a@b", "a b@c.com", "a@@c.com", "a@.com", "a@c."] {
            assert!(email(bad).is_err(), "{bad} should be invalid");
        }
    }

    #[test]
    fn usernames() {
        assert_eq!(username("Sam_01").unwrap(), "sam_01");
        assert!(username("ab").is_err());
        assert!(username("has space").is_err());
        assert!(username("emoji😀").is_err());
    }

    #[test]
    fn codes_are_normalised() {
        assert_eq!(code("code", " math ").unwrap(), "MATH");
        assert!(code("code", "no spaces").is_err());
    }

    #[test]
    fn text_bounds() {
        assert!(required_text("name", "   ", 10).is_err());
        assert!(required_text("name", "12345678901", 10).is_err());
        assert_eq!(required_text("name", " ok ", 10).unwrap(), "ok");
        assert_eq!(optional_text("d", Some("  "), 10).unwrap(), None);
    }

    #[test]
    fn pagination_is_clamped() {
        assert_eq!(page(None, None, 50, 100), (50, 0));
        assert_eq!(page(Some(9999), Some(-5), 50, 100), (100, 0));
        assert_eq!(page(Some(0), Some(10), 50, 100), (1, 10));
    }
}
