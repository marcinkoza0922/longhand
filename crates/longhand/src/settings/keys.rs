//! The keys a settings file accepts, read from its serde types: [`keys_of`]
//! deserializes a type from a stand-in that answers every struct with the
//! fields the struct asks for, and records the dotted path of every value
//! that isn't a struct (`prose.size`). Tests check the registry against it.
//!
//! A struct with a `#[serde(flatten)]` field is read as a map, which names
//! no fields: it is recorded as one key. Collect its parts one by one
//! ([`keys_under`]) instead.

use std::cell::RefCell;
use std::fmt;

use serde::Deserialize;
use serde::de::{self, DeserializeSeed, EnumAccess, IntoDeserializer as _, MapAccess, SeqAccess, VariantAccess, Visitor};

/// The dotted keys of every value in `T`, in its fields' order.
pub fn keys_of<T: for<'de> Deserialize<'de>>() -> Vec<String> {
    keys_under::<T>("")
}

/// [`keys_of`], each key under `prefix` (`language` → `language.dialect`).
pub fn keys_under<T: for<'de> Deserialize<'de>>(prefix: &str) -> Vec<String> {
    let keys = RefCell::new(Vec::new());
    // The stand-in's values are made up; whether `T` accepts them doesn't
    // matter, only the fields it asked for on the way.
    T::deserialize(Collector { path: prefix.to_owned(), keys: &keys }).ok();
    keys.into_inner()
}

#[derive(Debug)]
pub struct Stop(String);

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Stop {}

impl de::Error for Stop {
    fn custom<T: fmt::Display>(msg: T) -> Self {
        Self(msg.to_string())
    }
}

struct Collector<'a> {
    path: String,
    keys: &'a RefCell<Vec<String>>,
}

impl Collector<'_> {
    fn leaf(&self) {
        if !self.path.is_empty() {
            self.keys.borrow_mut().push(self.path.clone());
        }
    }
}

macro_rules! leaf {
    ($($method:ident => |$v:ident| $body:expr;)*) => {$(
        fn $method<V: Visitor<'de>>(self, $v: V) -> Result<V::Value, Stop> {
            self.leaf();
            $body
        }
    )*};
}

impl<'de> de::Deserializer<'de> for Collector<'_> {
    type Error = Stop;

    leaf! {
        // An untagged enum (`downscale`: a word or a number) reads anything.
        deserialize_any => |v| v.visit_str("ask");
        deserialize_bool => |v| v.visit_bool(false);
        deserialize_i8 => |v| v.visit_i64(1);
        deserialize_i16 => |v| v.visit_i64(1);
        deserialize_i32 => |v| v.visit_i64(1);
        deserialize_i64 => |v| v.visit_i64(1);
        deserialize_u8 => |v| v.visit_u64(1);
        deserialize_u16 => |v| v.visit_u64(1);
        deserialize_u32 => |v| v.visit_u64(1);
        deserialize_u64 => |v| v.visit_u64(1);
        deserialize_f32 => |v| v.visit_f64(1.);
        deserialize_f64 => |v| v.visit_f64(1.);
        deserialize_char => |v| v.visit_char('a');
        deserialize_str => |v| v.visit_str("");
        deserialize_string => |v| v.visit_str("");
        deserialize_bytes => |v| v.visit_bytes(&[]);
        deserialize_byte_buf => |v| v.visit_bytes(&[]);
        deserialize_option => |v| v.visit_none();
        deserialize_unit => |v| v.visit_unit();
        deserialize_seq => |v| v.visit_seq(Empty);
        deserialize_map => |v| v.visit_map(Empty);
        deserialize_identifier => |v| v.visit_str("");
        deserialize_ignored_any => |v| v.visit_unit();
    }

    fn deserialize_unit_struct<V: Visitor<'de>>(self, _: &'static str, v: V) -> Result<V::Value, Stop> {
        self.leaf();
        v.visit_unit()
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &'static str, v: V) -> Result<V::Value, Stop> {
        v.visit_newtype_struct(self)
    }

    fn deserialize_tuple<V: Visitor<'de>>(self, _: usize, v: V) -> Result<V::Value, Stop> {
        self.leaf();
        v.visit_seq(Empty)
    }

    fn deserialize_tuple_struct<V: Visitor<'de>>(self, _: &'static str, _: usize, v: V) -> Result<V::Value, Stop> {
        self.leaf();
        v.visit_seq(Empty)
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        fields: &'static [&'static str],
        v: V,
    ) -> Result<V::Value, Stop> {
        v.visit_map(Fields { fields, next: 0, path: self.path, keys: self.keys })
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        variants: &'static [&'static str],
        v: V,
    ) -> Result<V::Value, Stop> {
        self.leaf();
        let first = variants.first().copied().ok_or_else(|| Stop("an enum without variants".into()))?;
        v.visit_enum(FirstVariant(first))
    }
}

/// A struct's fields, each with a stand-in value.
struct Fields<'a> {
    fields: &'static [&'static str],
    next: usize,
    path: String,
    keys: &'a RefCell<Vec<String>>,
}

impl<'de> MapAccess<'de> for Fields<'_> {
    type Error = Stop;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, Stop> {
        let Some(field) = self.fields.get(self.next) else { return Ok(None) };
        seed.deserialize((*field).into_deserializer()).map(Some)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Stop> {
        let field = self.fields.get(self.next).copied().unwrap_or_default();
        self.next += 1;
        let path = if self.path.is_empty() { field.to_owned() } else { format!("{}.{field}", self.path) };
        seed.deserialize(Collector { path, keys: self.keys })
    }
}

/// An empty list or table.
struct Empty;

impl<'de> SeqAccess<'de> for Empty {
    type Error = Stop;

    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, _: T) -> Result<Option<T::Value>, Stop> {
        Ok(None)
    }
}

impl<'de> MapAccess<'de> for Empty {
    type Error = Stop;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, _: K) -> Result<Option<K::Value>, Stop> {
        Ok(None)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, _: V) -> Result<V::Value, Stop> {
        Err(Stop("a value without a key".into()))
    }
}

/// An enum's first variant, which must be a unit variant.
struct FirstVariant(&'static str);

impl<'de> EnumAccess<'de> for FirstVariant {
    type Error = Stop;
    type Variant = Self;

    fn variant_seed<V: DeserializeSeed<'de>>(self, seed: V) -> Result<(V::Value, Self), Stop> {
        let value = seed.deserialize(self.0.into_deserializer())?;
        Ok((value, self))
    }
}

impl<'de> VariantAccess<'de> for FirstVariant {
    type Error = Stop;

    fn unit_variant(self) -> Result<(), Stop> {
        Ok(())
    }

    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, _: T) -> Result<T::Value, Stop> {
        Err(Stop(format!("{}: not a unit variant", self.0)))
    }

    fn tuple_variant<V: Visitor<'de>>(self, _: usize, _: V) -> Result<V::Value, Stop> {
        Err(Stop(format!("{}: not a unit variant", self.0)))
    }

    fn struct_variant<V: Visitor<'de>>(self, _: &'static [&'static str], _: V) -> Result<V::Value, Stop> {
        Err(Stop(format!("{}: not a unit variant", self.0)))
    }
}
