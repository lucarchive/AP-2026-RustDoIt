//! Unit tests for the private helpers of `generation`

use super::*;

mod seeds {
    use super::*;

    #[test]
    fn generate_seeds_is_deterministic() {
        assert_eq!(generate_seeds(42), generate_seeds(42));
    }
}

mod vision {
    use super::*;

    #[test]
    fn radius_smaller_than_vision_range_is_refused() {
        let params = Params::default().with_archipelago_radius(1).with_vision_range(2);
        assert_eq!(generate(42, &params).unwrap_err(), GenError::VisionRangeTooHigh);
    }

    #[test]
    fn radius_equal_to_vision_range_is_refused() {
        let params = Params::default().with_archipelago_radius(1).with_vision_range(1);
        assert_eq!(generate(42, &params).unwrap_err(), GenError::VisionRangeTooHigh);
    }
}
