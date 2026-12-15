//! The Dust programming language library.
#![expect(incomplete_features)]
#![feature(inherent_associated_types, iterator_try_collect, step_trait)]

pub mod compiler;
pub mod constants;
pub mod diagnostic;
pub mod dust_type;
pub mod dust_value;
pub mod error;
pub mod instruction;
pub mod package;
pub mod program;
pub mod prototype;

mod context;
mod declaration_resolver;
mod prototype_emitter;
mod prototypes;
mod type_resolver;
mod value_parsers;

/// Determines an optimal inline capacity for `SmallVec<T>` based on the size of `T` and the target
/// platform's pointer size. Given a minimum capacity, it determines if extra elements can be added
/// without increasing the stack size. If there is no desired minimum, pass 0 as the `MINIMUM`
/// parameter. The returned value is always within `2..=(MINIMUM + 16)`.
///
/// This takes alignment and padding into account. For example, on 64-bit platforms,
/// `optimize_inline_capacity!(u32, 4)` returns 5 because `SmallVec<[u32; 5]>` ultimately has the
/// same stack size as `SmallVec<[u32; 4]>`.
#[macro_export]
macro_rules! optimize_inline_capacity {
    ($type: ty, $minimum: expr) => {{
        use smallvec::SmallVec;

        let minimum_small_vec_size = size_of::<SmallVec<[$type; $minimum]>>();
        let vec_size = size_of::<Vec<$type>>();

        if minimum_small_vec_size > vec_size && $minimum <= 2 {
            2
        } else {
            let target_size = if minimum_small_vec_size > vec_size {
                minimum_small_vec_size
            } else {
                vec_size
            };
            let checks = [
                size_of::<SmallVec<[$type; $minimum + 1]>>() <= target_size,
                size_of::<SmallVec<[$type; $minimum + 2]>>() <= target_size,
                size_of::<SmallVec<[$type; $minimum + 3]>>() <= target_size,
                size_of::<SmallVec<[$type; $minimum + 4]>>() <= target_size,
                size_of::<SmallVec<[$type; $minimum + 5]>>() <= target_size,
                size_of::<SmallVec<[$type; $minimum + 6]>>() <= target_size,
                size_of::<SmallVec<[$type; $minimum + 7]>>() <= target_size,
                size_of::<SmallVec<[$type; $minimum + 8]>>() <= target_size,
                size_of::<SmallVec<[$type; $minimum + 9]>>() <= target_size,
                size_of::<SmallVec<[$type; $minimum + 10]>>() <= target_size,
                size_of::<SmallVec<[$type; $minimum + 11]>>() <= target_size,
                size_of::<SmallVec<[$type; $minimum + 12]>>() <= target_size,
                size_of::<SmallVec<[$type; $minimum + 13]>>() <= target_size,
                size_of::<SmallVec<[$type; $minimum + 14]>>() <= target_size,
                size_of::<SmallVec<[$type; $minimum + 15]>>() <= target_size,
                size_of::<SmallVec<[$type; $minimum + 16]>>() <= target_size,
            ];

            let mut index = 0;

            while index < checks.len() && checks[index] {
                index += 1;
            }

            let capacity = $minimum + index;

            if capacity < 2 { 2 } else { capacity }
        }
    }};
}

#[cfg(test)]
#[expect(clippy::disallowed_macros)]
mod tests {
    #[test]
    fn optimal_inline_capacity_unit() {
        if cfg!(target_pointer_width = "64") {
            assert_eq!(optimize_inline_capacity!((), 0), 16);
        } else {
            todo!()
        }
    }

    #[test]
    fn optimal_inline_capacity_u8() {
        if cfg!(target_pointer_width = "64") {
            assert_eq!(optimize_inline_capacity!(u8, 0), 8);
        } else {
            todo!()
        }
    }

    #[test]
    fn optimal_inline_capacity_u16() {
        if cfg!(target_pointer_width = "64") {
            assert_eq!(optimize_inline_capacity!(u16, 0), 4);
        } else {
            todo!()
        }
    }

    #[test]
    fn optimal_inline_capacity_u32() {
        if cfg!(target_pointer_width = "64") {
            assert_eq!(optimize_inline_capacity!(u32, 0), 2);
            assert_eq!(optimize_inline_capacity!(u32, 4), 5);
        } else {
            todo!()
        }
    }

    #[test]
    fn optimal_inline_capacity_u64() {
        assert_eq!(optimize_inline_capacity!(u64, 0), 2);
    }

    #[test]
    fn optimal_inline_capacity_u128() {
        assert_eq!(optimize_inline_capacity!(u128, 0), 2);
    }
}
