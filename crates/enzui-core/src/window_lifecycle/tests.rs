use super::*;

fn ids<const N: usize>() -> [window::Id; N] {
    std::array::from_fn(|_| window::Id::unique())
}
