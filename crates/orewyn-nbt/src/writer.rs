//! The one walk that writes the binary form, expanded for each value type of NBT.

/// Defines how a value type of NBT is written. `$tag` has one variant for each tag type:
/// `$bytes`, `$ints` and `$longs` are those of the arrays. It defines three functions: the tag
/// type ID of a value, a value without its type and name, and the entries of a compound with
/// their end tag, in the order that `$entries` gives.
#[macro_export]
macro_rules! writer {
    (
        $tag:ident { $bytes:ident, $ints:ident, $longs:ident }
        $id_vis:vis fn $id:ident;
        $(#[$doc:meta])*
        $vis:vis fn $payload:ident;
        fn $compound:ident($map:ident: $map_type:ty) = $entries:expr;
        string = $string:path;
        list($list:ident) = ($element:expr, $items:expr);
    ) => {
        /// The tag type ID.
        $id_vis fn $id(value: &$tag) -> u8 {
            use $crate::tag;
            match value {
                $tag::Byte(_) => tag::BYTE,
                $tag::Short(_) => tag::SHORT,
                $tag::Int(_) => tag::INT,
                $tag::Long(_) => tag::LONG,
                $tag::Float(_) => tag::FLOAT,
                $tag::Double(_) => tag::DOUBLE,
                $tag::$bytes(_) => tag::BYTE_ARRAY,
                $tag::String(_) => tag::STRING,
                $tag::List(_) => tag::LIST,
                $tag::Compound(_) => tag::COMPOUND,
                $tag::$ints(_) => tag::INT_ARRAY,
                $tag::$longs(_) => tag::LONG_ARRAY,
            }
        }

        $(#[$doc])*
        $vis fn $payload(value: &$tag, out: &mut Vec<u8>) {
            match value {
                $tag::Byte(v) => out.extend(v.to_be_bytes()),
                $tag::Short(v) => out.extend(v.to_be_bytes()),
                $tag::Int(v) => out.extend(v.to_be_bytes()),
                $tag::Long(v) => out.extend(v.to_be_bytes()),
                $tag::Float(v) => out.extend(v.to_be_bytes()),
                $tag::Double(v) => out.extend(v.to_be_bytes()),
                $tag::$bytes(v) => {
                    $crate::write_length(v.len(), out);
                    out.extend(v.iter().map(|b| u8::from_be_bytes(b.to_be_bytes())));
                }
                $tag::String(s) => $string(s, out),
                $tag::List($list) => {
                    out.push($element);
                    $crate::write_length($items.len(), out);
                    for item in $items {
                        $payload(item, out);
                    }
                }
                $tag::Compound(c) => $compound(c, out),
                $tag::$ints(v) => {
                    $crate::write_length(v.len(), out);
                    for i in v {
                        out.extend(i.to_be_bytes());
                    }
                }
                $tag::$longs(v) => {
                    $crate::write_length(v.len(), out);
                    for i in v {
                        out.extend(i.to_be_bytes());
                    }
                }
            }
        }

        fn $compound($map: $map_type, out: &mut Vec<u8>) {
            for (name, value) in $entries {
                out.push($id(value));
                $string(name, out);
                $payload(value, out);
            }
            out.push($crate::tag::END);
        }
    };
}
