//! Reading `a{sv}` result dictionaries tolerantly.
use std::collections::HashMap;
use std::os::fd::OwnedFd;
use zbus::zvariant::{OwnedValue, Value};

/// A result or option dictionary (`a{sv}`).
///
/// Missing or ill-typed values yield `None` or an empty list. List getters
/// skip entries of the wrong type.
#[derive(Debug, Default)]
pub struct Results(pub HashMap<String, OwnedValue>);

impl Results {
    /// The raw value of `key`.
    pub fn get(&self, key: &str) -> Option<&Value<'static>> {
        self.0.get(key).map(|v| &**v)
    }

    /// A string or the text of an object path.
    pub fn string(&self, key: &str) -> Option<String> {
        match self.get(key)? {
            Value::Str(s) => Some(s.as_str().to_owned()),
            Value::ObjectPath(p) => Some(p.as_str().to_owned()),
            _ => None,
        }
    }

    /// A boolean value.
    pub fn bool(&self, key: &str) -> Option<bool> {
        match self.get(key)? {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// An unsigned integer or a nonnegative signed 32-bit or 64-bit integer.
    pub fn u64(&self, key: &str) -> Option<u64> {
        value_u64(self.get(key)?)
    }

    /// An unsigned 32-bit value (wider values saturate).
    pub fn u32(&self, key: &str) -> Option<u32> {
        self.u64(key).map(|v| u32::try_from(v).unwrap_or(u32::MAX))
    }

    /// A float or an integer accepted by [`Self::u64`], converted to `f64`.
    pub fn f64(&self, key: &str) -> Option<f64> {
        match self.get(key)? {
            Value::F64(v) => Some(*v),
            other => value_u64(other).map(|v| v as f64),
        }
    }

    /// An array of strings.
    pub fn strings(&self, key: &str) -> Vec<String> {
        match self.get(key) {
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(|v| match v {
                    Value::Str(s) => Some(s.as_str().to_owned()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// An array of booleans.
    pub fn bools(&self, key: &str) -> Vec<bool> {
        match self.get(key) {
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(|v| match v {
                    Value::Bool(b) => Some(*b),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// A `(iiii)` rectangle.
    pub fn rect(&self, key: &str) -> Option<crate::Rect> {
        rect_of(self.get(key)?)
    }

    /// An `aa{sv}` list of dictionaries.
    pub fn list(&self, key: &str) -> Vec<Results> {
        match self.get(key) {
            Some(Value::Array(a)) => a.iter().filter_map(dict_of).collect(),
            _ => Vec::new(),
        }
    }

    /// A nested `a{sv}` dictionary.
    pub fn dict(&self, key: &str) -> Option<Results> {
        dict_of(self.get(key)?)
    }

    /// Removes `key` and returns a duplicate of its descriptor if available.
    pub fn take_fd(&mut self, key: &str) -> Option<OwnedFd> {
        use std::os::fd::AsFd;
        let value = self.0.remove(key)?;
        match &*value {
            Value::Fd(fd) => fd.as_fd().try_clone_to_owned().ok(),
            _ => None,
        }
    }
}

fn value_u64(value: &Value<'_>) -> Option<u64> {
    Some(match value {
        Value::U8(v) => u64::from(*v),
        Value::U16(v) => u64::from(*v),
        Value::U32(v) => u64::from(*v),
        Value::U64(v) => *v,
        Value::I32(v) => u64::try_from(*v).ok()?,
        Value::I64(v) => u64::try_from(*v).ok()?,
        _ => return None,
    })
}

pub(crate) fn dict_of(value: &Value<'_>) -> Option<Results> {
    let Value::Dict(dict) = value else {
        return None;
    };
    let map: HashMap<String, OwnedValue> = HashMap::try_from(dict.try_clone().ok()?).ok()?;
    Some(Results(map))
}

fn rect_of(value: &Value<'_>) -> Option<crate::Rect> {
    let Value::Structure(s) = value else {
        return None;
    };
    let fields = s.fields();
    let int = |i: usize| match fields.get(i)? {
        Value::I32(v) => Some(*v),
        _ => None,
    };
    Some(crate::Rect {
        x: int(0)?,
        y: int(1)?,
        width: int(2)?,
        height: int(3)?,
    })
}
