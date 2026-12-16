//! Shape inference shared by the TypeScript and JSON Schema generators
//! (Task 1058). Rules are specified in docs/SPEC.md §4.5.
//!
//! A [`Shape`] summarizes every value seen at one position of the sample:
//!
//! * values of one JSON type merge into one shape (all array elements are
//!   observed at the same position, so an array of objects yields one object
//!   shape whose fields are the union of the elements' keys);
//! * values of different types at one position form a [`Shape::Union`] with at
//!   most one member per type;
//! * an object field is *optional* when some observed objects lack it;
//! * a number position is an integer only if every observed number was written
//!   without a fraction or exponent; it is *wide* if one of those integers is
//!   outside the signed 64-bit range (C# and Rust then use wider types);
//! * the items of arrays that were always empty are [`Shape::Unknown`].
//!
//! Inference is a single pass over the value. Its recursion depth is bounded by
//! the parser's nesting limit (docs/SPEC.md §7).

use std::collections::HashMap;

use crate::domain::JsonValue;

/// The JSON type of one union member, in the order members are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Object,
    Array,
    String,
    Number,
    Boolean,
    Null,
}

impl Kind {
    fn of(value: &JsonValue) -> Self {
        match value {
            JsonValue::Object(_) => Self::Object,
            JsonValue::Array(_) => Self::Array,
            JsonValue::String(_) => Self::String,
            JsonValue::Number(_) => Self::Number,
            JsonValue::Bool(_) => Self::Boolean,
            JsonValue::Null => Self::Null,
        }
    }
}

/// Everything observed at one position of the sample.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Shape {
    /// Nothing was observed (the items of an always-empty array).
    Unknown,
    Null,
    Boolean,
    /// `integer` is true when every observed number had no fraction or exponent;
    /// `wide` when some observed integer is outside the signed 64-bit range.
    Number {
        integer: bool,
        wide: bool,
    },
    String,
    /// Element shape merged over all elements of all observed arrays.
    Array(Box<Shape>),
    Object(ObjectShape),
    /// Two or more kinds; members are never `Unknown` or `Union`, have
    /// distinct kinds and are sorted by [`Kind`].
    Union(Vec<Shape>),
}

/// Fields of all objects observed at one position.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct ObjectShape {
    /// Fields in first-seen order.
    pub(crate) fields: Vec<Field>,
    /// Number of objects observed.
    pub(crate) samples: usize,
    index: HashMap<String, usize>,
}

/// One object member.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Field {
    pub(crate) name: String,
    pub(crate) shape: Shape,
    /// Number of observed objects that contained this field.
    pub(crate) present: usize,
}

impl Field {
    /// Missing from at least one observed object.
    pub(crate) fn is_optional(&self, samples: usize) -> bool {
        self.present < samples
    }
}

impl ObjectShape {
    /// Fields in output order: first-seen, or sorted by name (code point order).
    pub(crate) fn ordered_fields(&self, sort: bool) -> Vec<&Field> {
        let mut fields: Vec<&Field> = self.fields.iter().collect();
        if sort {
            fields.sort_by(|a, b| a.name.cmp(&b.name));
        }
        fields
    }
}

impl Shape {
    /// The shape of one sample value.
    pub(crate) fn of(value: &JsonValue) -> Self {
        let mut shape = Self::Unknown;
        shape.observe(value);
        shape
    }

    /// Union members, or the shape itself as a one-element list.
    #[cfg(test)]
    pub(crate) fn members(&self) -> Vec<&Shape> {
        match self {
            Self::Union(members) => members.iter().collect(),
            other => vec![other],
        }
    }

    fn kind(&self) -> Option<Kind> {
        match self {
            Self::Unknown | Self::Union(_) => None,
            Self::Null => Some(Kind::Null),
            Self::Boolean => Some(Kind::Boolean),
            Self::Number { .. } => Some(Kind::Number),
            Self::String => Some(Kind::String),
            Self::Array(_) => Some(Kind::Array),
            Self::Object(_) => Some(Kind::Object),
        }
    }

    fn empty(kind: Kind) -> Self {
        match kind {
            Kind::Null => Self::Null,
            Kind::Boolean => Self::Boolean,
            Kind::Number => Self::Number {
                integer: true,
                wide: false,
            },
            Kind::String => Self::String,
            Kind::Array => Self::Array(Box::new(Self::Unknown)),
            Kind::Object => Self::Object(ObjectShape::default()),
        }
    }

    /// Folds one more value observed at this position into the shape.
    pub(crate) fn observe(&mut self, value: &JsonValue) {
        let kind = Kind::of(value);
        match self {
            Self::Unknown => {
                *self = Self::empty(kind);
                self.observe_same_kind(value);
            }
            Self::Union(members) => {
                let i = match members.iter().position(|m| m.kind() == Some(kind)) {
                    Some(i) => i,
                    None => {
                        members.push(Self::empty(kind));
                        members.sort_by_key(Shape::kind);
                        members
                            .iter()
                            .position(|m| m.kind() == Some(kind))
                            .unwrap_or_default()
                    }
                };
                members[i].observe_same_kind(value);
            }
            other if other.kind() == Some(kind) => other.observe_same_kind(value),
            other => {
                let previous = std::mem::replace(other, Self::Unknown);
                let mut members = vec![previous, Self::empty(kind)];
                members.sort_by_key(Shape::kind);
                *other = Self::Union(members);
                other.observe(value);
            }
        }
    }

    /// `self.kind()` must equal the kind of `value`.
    fn observe_same_kind(&mut self, value: &JsonValue) {
        match (self, value) {
            (Self::Number { integer, wide }, JsonValue::Number(n)) => {
                let is_integer = is_integer_text(&n.to_string());
                *integer &= is_integer;
                *wide |= is_integer && n.as_i64().is_none();
            }
            (Self::Array(item), JsonValue::Array(values)) => {
                for v in values {
                    item.observe(v);
                }
            }
            (Self::Object(object), JsonValue::Object(map)) => {
                object.samples += 1;
                for (key, v) in map {
                    let i = match object.index.get(key) {
                        Some(&i) => i,
                        None => {
                            object.index.insert(key.clone(), object.fields.len());
                            object.fields.push(Field {
                                name: key.clone(),
                                shape: Self::Unknown,
                                present: 0,
                            });
                            object.fields.len() - 1
                        }
                    };
                    let field = &mut object.fields[i];
                    field.present += 1;
                    field.shape.observe(v);
                }
            }
            _ => {}
        }
    }
}

/// JSON number text without a fraction or exponent (`-12`, not `1.0` or `1e3`).
fn is_integer_text(text: &str) -> bool {
    !text.contains(['.', 'e', 'E'])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(s: &str) -> Shape {
        Shape::of(&serde_json::from_str(s).unwrap())
    }

    #[test]
    fn scalars() {
        assert_eq!(shape("null"), Shape::Null);
        assert_eq!(shape("true"), Shape::Boolean);
        assert_eq!(shape("\"x\""), Shape::String);
        assert_eq!(
            shape("-3"),
            Shape::Number {
                integer: true,
                wide: false
            }
        );
        assert_eq!(
            shape("3.0"),
            Shape::Number {
                integer: false,
                wide: false
            }
        );
        assert_eq!(
            shape("1e3"),
            Shape::Number {
                integer: false,
                wide: false
            }
        );
    }

    #[test]
    fn integers_outside_i64_are_wide() {
        assert_eq!(
            shape("[1, 18446744073709551615]"),
            Shape::Array(Box::new(Shape::Number {
                integer: true,
                wide: true
            }))
        );
        assert_eq!(
            shape("[-9223372036854775808, 1e30]"),
            Shape::Array(Box::new(Shape::Number {
                integer: false,
                wide: false
            }))
        );
    }

    #[test]
    fn arrays_merge_their_elements() {
        assert_eq!(shape("[]"), Shape::Array(Box::new(Shape::Unknown)));
        assert_eq!(
            shape("[1, 2.5]"),
            Shape::Array(Box::new(Shape::Number {
                integer: false,
                wide: false
            }))
        );
        assert_eq!(
            shape("[null, \"a\", 1]"),
            Shape::Array(Box::new(Shape::Union(vec![
                Shape::String,
                Shape::Number {
                    integer: true,
                    wide: false
                },
                Shape::Null
            ])))
        );
        // Element arrays merge too: [[], [1]] has number items.
        assert_eq!(
            shape("[[], [1]]"),
            Shape::Array(Box::new(Shape::Array(Box::new(Shape::Number {
                integer: true,
                wide: false
            }))))
        );
    }

    #[test]
    fn objects_in_arrays_merge_with_optional_fields() {
        let Shape::Array(item) = shape(r#"[{"a":1,"b":"x"},{"a":2,"c":null},{"a":3,"b":null}]"#)
        else {
            panic!("array expected")
        };
        let Shape::Object(o) = *item else {
            panic!("object expected")
        };
        assert_eq!(o.samples, 3);
        let names: Vec<&str> = o.fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["a", "b", "c"]);
        assert!(!o.fields[0].is_optional(o.samples));
        assert!(o.fields[1].is_optional(o.samples));
        assert_eq!(
            o.fields[1].shape,
            Shape::Union(vec![Shape::String, Shape::Null])
        );
        assert_eq!(o.fields[2].shape, Shape::Null);
        let sorted: Vec<&str> = o
            .ordered_fields(true)
            .iter()
            .map(|f| f.name.as_str())
            .collect();
        assert_eq!(sorted, ["a", "b", "c"]);
    }

    #[test]
    fn union_members_are_unique_and_ordered() {
        let s = shape(r#"[1, "a", {"x":1}, [true], null, 2, "b", {"y":2}]"#);
        let Shape::Array(item) = s else { panic!() };
        let kinds: Vec<Option<Kind>> = item.members().iter().map(|m| m.kind()).collect();
        assert_eq!(
            kinds,
            [
                Some(Kind::Object),
                Some(Kind::Array),
                Some(Kind::String),
                Some(Kind::Number),
                Some(Kind::Null)
            ]
        );
        // The two objects merged into one shape with two optional fields.
        let Shape::Object(o) = item.members()[0] else {
            panic!()
        };
        assert_eq!(o.samples, 2);
        assert!(o.fields.iter().all(|f| f.is_optional(o.samples)));
    }
}
