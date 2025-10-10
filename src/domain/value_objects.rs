use crate::errors::AppError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use validator::Validate;

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct CardData {
    #[validate(length(min = 12, max = 19))]
    pub card_number: String,
    #[validate(range(min = 1, max = 12))]
    pub exp_month: u8,
    #[validate(range(min = 2000, max = 2100))]
    pub exp_year: u16,
    #[validate(length(min = 3, max = 4))]
    pub cvv: String,
}

impl CardData {
    pub fn last4(&self) -> Result<String, AppError> {
        if self.card_number.len() < 4 {
            return Err(AppError::Validation("card number too short".to_string()));
        }

        Ok(self.card_number[self.card_number.len() - 4..].to_string())
    }

    pub fn fingerprint(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.card_number.as_bytes());
        hasher.update([self.exp_month]);
        hasher.update(self.exp_year.to_be_bytes());
        hex::encode(hasher.finalize())
    }
}

#[cfg(test)]
mod tests {
    use super::CardData;

    #[test]
    fn card_fingerprint_is_deterministic() {
        let card = CardData {
            card_number: "4242424242424242".to_string(),
            exp_month: 12,
            exp_year: 2030,
            cvv: "123".to_string(),
        };

        assert_eq!(card.fingerprint(), card.fingerprint());
    }
}
