//! The server's part of the shared documents, with `yrs` (Yjs in Rust). It checks, merges and diffs
//! updates as the browsers send them, and never reads what's in them: the browser that saves turns
//! the document into the page's Markdown.

use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{StateVector, Update};

/// The most one update may hold.
pub const MAX_UPDATE: usize = 256 * 1024;
/// The most a session's document may hold, merged updates and waiting ones together.
pub const MAX_DOCUMENT: usize = 2 * 1024 * 1024;
/// Updates up to this size go out with their broadcast; bigger ones are fetched (Reverb's messages
/// are limited to 10 KB).
pub const BROADCAST_LIMIT: usize = 6 * 1024;

pub type Error = yrs::encoding::read::Error;

/// A document with nothing in it.
pub fn empty() -> Vec<u8> {
    Update::new().encode_v1()
}

/// Whether `update` is a Yjs update at all.
pub fn check(update: &[u8]) -> Result<(), Error> {
    plausible(update)?;
    Update::decode_v1(update).map(|_| ())
}

/// Refuses bytes whose first number, the count of what follows, is more than they could hold.
/// `yrs` sets aside room for that many entries before reading one, so a few bytes claiming
/// billions would have the server claim gigabytes. Each entry takes at least a byte.
fn plausible(bytes: &[u8]) -> Result<(), Error> {
    let mut count: u64 = 0;
    for (index, byte) in bytes.iter().take(5).enumerate() {
        count |= u64::from(byte & 0x7f) << (7 * index);
        if byte & 0x80 == 0 {
            return match count <= bytes.len() as u64 {
                true => Ok(()),
                false => Err(Error::UnexpectedValue),
            };
        }
    }
    Err(Error::InvalidVarInt)
}

/// `updates` as one. Updates commute, so the order doesn't matter.
pub fn merge<B: AsRef<[u8]>>(updates: impl IntoIterator<Item = B>) -> Result<Vec<u8>, Error> {
    yrs::merge_updates_v1(updates)
}

/// What a browser whose document is at `vector` (a state vector) lacks of `state`.
pub fn missing(state: &[u8], vector: &[u8]) -> Result<Vec<u8>, Error> {
    plausible(vector)?;
    StateVector::decode_v1(vector)?;
    yrs::diff_updates_v1(state, vector)
}

/// The state vector of `state`: what it holds, for a browser to send what the server lacks.
pub fn vector(state: &[u8]) -> Result<Vec<u8>, Error> {
    yrs::encode_state_vector_from_update_v1(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use yrs::{Doc, GetString, ReadTxn, Text, Transact};

    fn typed(doc: &Doc, at: u32, words: &str) -> Vec<u8> {
        let text = doc.get_or_insert_text("title");
        let before = doc.transact().state_vector();
        let mut txn = doc.transact_mut();
        text.insert(&mut txn, at, words);
        drop(txn);
        doc.transact().encode_state_as_update_v1(&before)
    }

    fn read(state: &[u8]) -> String {
        let doc = Doc::new();
        let text = doc.get_or_insert_text("title");
        doc.transact_mut()
            .apply_update(Update::decode_v1(state).unwrap())
            .unwrap();
        text.get_string(&doc.transact())
    }

    #[test]
    fn co_editing_1_updates_from_two_people_merge_in_any_order() {
        let (ada, wren) = (Doc::with_client_id(1), Doc::with_client_id(2));
        let first = typed(&ada, 0, "Hello");
        wren.transact_mut()
            .apply_update(Update::decode_v1(&first).unwrap())
            .unwrap();
        let ada_more = typed(&ada, 5, " world");
        let wren_more = typed(&wren, 0, "Oh! ");

        let one = merge([&first, &ada_more, &wren_more]).unwrap();
        let other = merge([&merge([&wren_more, &first]).unwrap(), &ada_more]).unwrap();

        assert_eq!(read(&one), "Oh! Hello world");
        assert_eq!(read(&other), read(&one));
        assert_eq!(
            read(&merge([&one, &one]).unwrap()),
            read(&one),
            "applying twice changes nothing"
        );
    }

    #[test]
    fn co_editing_1_a_browser_gets_only_what_it_lacks() {
        let ada = Doc::with_client_id(1);
        let first = typed(&ada, 0, "Hello");
        let wren = Doc::with_client_id(2);
        wren.transact_mut()
            .apply_update(Update::decode_v1(&first).unwrap())
            .unwrap();
        let later = typed(&ada, 5, " again");
        let state = merge([&first, &later]).unwrap();

        let wren_vector = wren.transact().state_vector();
        let lacking = missing(&state, &wren_vector.encode_v1()).unwrap();
        wren.transact_mut()
            .apply_update(Update::decode_v1(&lacking).unwrap())
            .unwrap();

        assert!(lacking.len() < state.len());
        assert_eq!(
            wren.get_or_insert_text("title").get_string(&wren.transact()),
            "Hello again"
        );
        assert!(vector(&state).is_ok());
    }

    #[test]
    fn co_editing_1_broken_updates_are_refused() {
        assert!(check(&[0xff, 0xff, 0xff]).is_err());
        assert!(missing(&empty(), &[0xff, 0xff]).is_err());
        assert!(check(&empty()).is_ok());
        assert_eq!(read(&empty()), "");
    }

    #[test]
    fn counts_bigger_than_the_bytes_are_refused_before_decoding() {
        // `80 80 80 80 01` claims 2^28 entries in five bytes.
        let claims_billions = [0x80, 0x80, 0x80, 0x80, 0x01];
        assert!(check(&claims_billions).is_err());
        assert!(missing(&empty(), &claims_billions).is_err());
        assert!(check(&[0x80, 0x80, 0x80, 0x80, 0x80, 0x01]).is_err());

        let doc = Doc::new();
        let update = typed(&doc, 0, "Hello");
        assert!(check(&update).is_ok());
        assert!(missing(&update, &doc.transact().state_vector().encode_v1()).is_ok());
        assert!(check(&empty()).is_ok());
    }
}
