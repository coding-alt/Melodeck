use aes::Aes128;
use base64::{engine::general_purpose::STANDARD, Engine};
use cbc::cipher::{block_padding::Pkcs7, BlockEncryptMut, KeyIvInit};
use md5::{Digest, Md5};
use num_bigint::BigUint;
use num_traits::Num;

const NETEASE_IV: &str = "0102030405060708";
const NETEASE_KEY_ONE: &str = "0CoJUm6Qyw8W8jud";
const NETEASE_KEY_TWO: &str = "xYz9Kq2LmN8pR4sT";
const NETEASE_MODULUS_HEX: &str = "e0b509f6259df8642dbc35662901477df22677ec152b5ff68ace615bb7b725152b3ab17a876aea8a5aa76d2e417629ec4ee341f56135fccf695280104e0312ecbda92557c93870114af6c9d05c4f7f0c3685b7a46bee255932575cce10b424d813cfe4875d3e82047b97ddef52741d546b8e289dc6935b3ece0462db0a22b8e7";

type Aes128CbcEnc = cbc::Encryptor<Aes128>;

pub fn md5_hex(text: &str) -> String {
    let digest = Md5::digest(text.as_bytes());
    format!("{digest:x}")
}

pub fn aes128_cbc_base64(text: &str, key: &str, iv: &str) -> String {
    let cipher = Aes128CbcEnc::new(key.as_bytes().into(), iv.as_bytes().into());
    let encrypted = cipher.encrypt_padded_vec_mut::<Pkcs7>(text.as_bytes());
    STANDARD.encode(encrypted)
}

fn netease_rsa_key(key: &str) -> String {
    let reversed = key.chars().rev().collect::<String>();
    let message = BigUint::from_bytes_be(reversed.as_bytes());
    let exponent = BigUint::from(65_537u32);
    let modulus = BigUint::from_str_radix(NETEASE_MODULUS_HEX, 16).expect("valid modulus");
    let encrypted = message.modpow(&exponent, &modulus);
    format!("{encrypted:0>256x}")
}

pub fn netease_weapi_params(json: &str) -> String {
    let first = aes128_cbc_base64(json, NETEASE_KEY_ONE, NETEASE_IV);
    aes128_cbc_base64(&first, NETEASE_KEY_TWO, NETEASE_IV)
}

pub fn netease_weapi_body(json: &str) -> String {
    let params = netease_weapi_params(json)
        .replace('+', "%2B")
        .replace('/', "%2F")
        .replace('=', "%3D");
    format!(
        "params={params}&encSecKey={}",
        netease_rsa_key(NETEASE_KEY_TWO)
    )
}

pub fn form_encode(pairs: &[(&str, &str)]) -> String {
    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
    serializer.extend_pairs(pairs);
    serializer.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn netease_matches_reference_vector() {
        assert_eq!(
            netease_weapi_params("{\"a\":1}"),
            "YAwRl+G2bY1p+OPVaNP5X8s9Uhpi3XTuYj7MQLpJqic="
        );
        let key = netease_rsa_key(NETEASE_KEY_TWO);
        assert_eq!(
            key,
            "140045a002b91307e676d6ffa2aeb6db1ebf4fb93efbb4b5bcb4130cbbf58f0492d8beae356e0797f638618aff2b6874c4cc55ccc3c150c63d7acb1f3219533599ff220fe2c0c8d2e0fc04e3d8b0a1734028169acee3d66f14eb41453b746236c6ed368f7de91ab749474d540f5744497849353f7dc2c05d4461fdb9b5de86d2"
        );
    }

    #[test]
    fn kugou_md5_recipe() {
        assert_eq!(md5_hex("abc"), "900150983cd24fb0d6963f7d28e17f72");
    }
}
