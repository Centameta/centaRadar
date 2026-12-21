//! Plane A deterministic strategy boundary.

#[cfg(test)]
mod tests {
    use std::mem::size_of_val;

    use nautilus_model::types::{Price, Quantity};

    #[test]
    fn nautilus_price_and_quantity_use_128_bit_precision() {
        let price = Price::from("1.0000000000000001");
        let quantity = Quantity::from("1.0000000000000001");

        assert_eq!(size_of_val(&price.raw()), 16);
        assert_eq!(size_of_val(&quantity.raw()), 16);
        assert_eq!(price.to_string(), "1.0000000000000001");
        assert_eq!(quantity.to_string(), "1.0000000000000001");
    }
}
