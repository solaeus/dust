use dust_syntax::reader::SyntaxReader;

use crate::error::CompileError;

macro_rules! parse_integer {
    ($source:expr, $type:ty, $reader:expr) => {{
        let mut value: $type = 0;
        let mut negate = false;

        let digits = if $source.first() == Some(&b'-') {
            negate = true;
            &$source[1..]
        } else {
            $source
        };

        for &byte in digits {
            if byte == b'_' {
                continue;
            }

            let digit = byte - b'0';

            value = value
                .checked_mul(10)
                .and_then(|value| value.checked_add(digit as $type))
                .ok_or_else(|| CompileError::ConstantValueOverflow {
                    position: $reader.position(),
                })?;
        }

        if negate {
            value = value
                .checked_neg()
                .ok_or_else(|| CompileError::ConstantValueOverflow {
                    position: $reader.position(),
                })?;
        }

        Ok(value)
    }};
}

macro_rules! create_unsigned_integer_from_hexadecimal {
    ($source:expr, $type:ty, $reader:expr) => {{
        let mut value: $type = 0;

        for &byte in $source {
            if byte == b'_' {
                continue;
            }

            let digit = match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                b'A'..=b'F' => byte - b'A' + 10,
                _ => continue,
            };

            value = value
                .checked_mul(16)
                .and_then(|value| value.checked_add(digit))
                .ok_or_else(|| CompileError::ConstantValueOverflow {
                    position: $reader.position(),
                })?;
        }

        Ok(value)
    }};
}

macro_rules! parse_float {
    ($source:expr, $type:ty, $reader:expr) => {{
        if $source == b"NaN" {
            return Ok(<$type>::NAN);
        }

        if $source == b"Infinity" {
            return Ok(<$type>::INFINITY);
        }

        if $source == b"-Infinity" {
            return Ok(<$type>::NEG_INFINITY);
        }

        let mut negate = false;

        let digits = if $source.first() == Some(&b'-') {
            negate = true;
            &$source[1..]
        } else {
            $source
        };

        let mut mantissa = 0_u64;

        let mut fraction_digits = 0_i32;
        let mut in_fraction = false;

        let mut exponent = 0_i32;
        let mut exponent_value = 0_i32;
        let mut in_exponent = false;
        let mut in_negative_exponent = false;

        for &byte in digits {
            if byte == b'_' {
                continue;
            }

            if in_exponent {
                if byte == b'-' {
                    in_negative_exponent = true;
                } else if byte == b'+' {
                } else if byte.is_ascii_digit() {
                    let digit = byte - b'0';
                    exponent_value = exponent_value
                        .checked_mul(10)
                        .and_then(|value| value.checked_add(digit as i32))
                        .ok_or_else(|| CompileError::ConstantValueOverflow {
                            position: $reader.position(),
                        })?;
                }

                continue;
            }

            if byte == b'.' {
                in_fraction = true;

                continue;
            }

            if byte == b'e' || byte == b'E' {
                in_exponent = true;

                continue;
            }

            let digit = (byte - b'0') as u64;

            mantissa = mantissa
                .checked_mul(10)
                .and_then(|value| value.checked_add(digit))
                .ok_or_else(|| CompileError::ConstantValueOverflow {
                    position: $reader.position(),
                })?;

            if in_fraction {
                fraction_digits += 1;
            }
        }

        if in_negative_exponent {
            exponent = -exponent;
        }

        exponent = exponent - fraction_digits + exponent_value;

        let mut value = (mantissa as $type) * (10 as $type).powi(exponent);

        if negate {
            value = -value;
        }

        Ok(value)
    }};
}

pub fn parse_i8(source: &[u8], reader: SyntaxReader) -> Result<i8, CompileError> {
    parse_integer!(source, i8, reader)
}

pub fn parse_i16(source: &[u8], reader: SyntaxReader) -> Result<i16, CompileError> {
    parse_integer!(source, i16, reader)
}

pub fn parse_i32(source: &[u8], reader: SyntaxReader) -> Result<i32, CompileError> {
    parse_integer!(source, i32, reader)
}

pub fn parse_i64(source: &[u8], reader: SyntaxReader) -> Result<i64, CompileError> {
    parse_integer!(source, i64, reader)
}

pub fn parse_i128(source: &[u8], reader: SyntaxReader) -> Result<i128, CompileError> {
    parse_integer!(source, i128, reader)
}

pub fn parse_u8(source: &[u8], reader: SyntaxReader) -> Result<u8, CompileError> {
    parse_integer!(source, u8, reader)
}

pub fn parse_u16(source: &[u8], reader: SyntaxReader) -> Result<u16, CompileError> {
    parse_integer!(source, u16, reader)
}

pub fn parse_u32(source: &[u8], reader: SyntaxReader) -> Result<u32, CompileError> {
    parse_integer!(source, u32, reader)
}

pub fn parse_u64(source: &[u8], reader: SyntaxReader) -> Result<u64, CompileError> {
    parse_integer!(source, u64, reader)
}

pub fn parse_u128(source: &[u8], reader: SyntaxReader) -> Result<u128, CompileError> {
    parse_integer!(source, u128, reader)
}

pub fn parse_usize(source: &[u8], reader: SyntaxReader) -> Result<usize, CompileError> {
    parse_integer!(source, usize, reader)
}

pub fn parse_f32(source: &[u8], reader: SyntaxReader) -> Result<f32, CompileError> {
    parse_float!(source, f32, reader)
}

pub fn parse_f64(source: &[u8], reader: SyntaxReader) -> Result<f64, CompileError> {
    parse_float!(source, f64, reader)
}

pub fn parse_hexadecimal_u8(source: &[u8], reader: SyntaxReader) -> Result<u8, CompileError> {
    create_unsigned_integer_from_hexadecimal!(source, u8, reader)
}

pub fn parse_char(source: &[u8]) -> char {
    if source[0].is_ascii() {
        char::from_u32(source[0] as u32)
    } else {
        let mut char_value = source[0] as u32;

        for byte in &source[1..] {
            char_value = (char_value << 6) | (byte & 0b0011_1111) as u32;
        }

        char::from_u32(char_value)
    }
    .unwrap_or('�')
}
