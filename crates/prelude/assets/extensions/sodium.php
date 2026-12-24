<?php

class SodiumException extends Exception {}

#[Mago\AvailableSince(80600)]
final class SodiumCryptoXofShake128State
{
    private function __construct() {}
}

#[Mago\AvailableSince(80600)]
final class SodiumCryptoXofShake256State
{
    private function __construct() {}
}

#[Mago\AvailableSince(80600)]
final class SodiumCryptoXofTurboshake128State
{
    private function __construct() {}
}

#[Mago\AvailableSince(80600)]
final class SodiumCryptoXofTurboshake256State
{
    private function __construct() {}
}

#[Mago\AvailableSince(80100)]
function sodium_crypto_core_ristretto255_add(string $p, string $q): string {}

#[Mago\AvailableSince(80100)]
function sodium_crypto_core_ristretto255_from_hash(string $s): string {}

#[Mago\AvailableSince(80100)]
function sodium_crypto_core_ristretto255_is_valid_point(string $s): bool {}

#[Mago\AvailableSince(80100)]
function sodium_crypto_core_ristretto255_random(): string {}

#[Mago\AvailableSince(80100)]
function sodium_crypto_core_ristretto255_scalar_add(string $x, string $y): string {}

#[Mago\AvailableSince(80100)]
function sodium_crypto_core_ristretto255_scalar_complement(string $s): string {}

#[Mago\AvailableSince(80100)]
function sodium_crypto_core_ristretto255_scalar_invert(string $s): string {}

#[Mago\AvailableSince(80100)]
function sodium_crypto_core_ristretto255_scalar_mul(string $x, string $y): string {}

#[Mago\AvailableSince(80100)]
function sodium_crypto_core_ristretto255_scalar_negate(string $s): string {}

#[Mago\AvailableSince(80100)]
function sodium_crypto_core_ristretto255_scalar_reduce(string $s): string {}

#[Mago\AvailableSince(80100)]
function sodium_crypto_core_ristretto255_scalar_sub(string $x, string $y): string {}

#[Mago\AvailableSince(80100)]
function sodium_crypto_core_ristretto255_scalar_random(): string {}

#[Mago\AvailableSince(80100)]
function sodium_crypto_core_ristretto255_sub(string $p, string $q): string {}

#[Mago\AvailableSince(80100)]
function sodium_crypto_scalarmult_ristretto255(string $n, string $p): string {}

#[Mago\AvailableSince(80100)]
function sodium_crypto_scalarmult_ristretto255_base(string $n): string {}

#[Mago\AvailableSince(80100)]
function sodium_crypto_stream_xchacha20(int $length, string $nonce, string $key): string {}

#[Mago\AvailableSince(80100)]
function sodium_crypto_stream_xchacha20_xor(string $message, string $nonce, string $key): string {}

#[Mago\AvailableSince(80200)]
function sodium_crypto_stream_xchacha20_xor_ic(string $message, string $nonce, int $counter, string $key): string {}

#[Mago\AvailableSince(80100)]
function sodium_crypto_stream_xchacha20_keygen(): string {}

function sodium_crypto_aead_aes256gcm_is_available(): bool {}

/**
 * @throws SodiumException
 */
function sodium_crypto_aead_aes256gcm_decrypt(
    string $ciphertext,
    string $additional_data,
    string $nonce,
    string $key,
): string|false {}

/**
 * @throws SodiumException
 */
function sodium_crypto_aead_aes256gcm_encrypt(
    string $message,
    string $additional_data,
    string $nonce,
    string $key,
): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_aead_chacha20poly1305_decrypt(
    string $ciphertext,
    string $additional_data,
    string $nonce,
    string $key,
): string|false {}

/**
 * @throws SodiumException
 */
function sodium_crypto_aead_chacha20poly1305_encrypt(
    string $message,
    string $additional_data,
    string $nonce,
    string $key,
): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_aead_chacha20poly1305_ietf_decrypt(
    string $ciphertext,
    string $additional_data,
    string $nonce,
    string $key,
): string|false {}

/**
 * @throws SodiumException
 */
function sodium_crypto_aead_chacha20poly1305_ietf_encrypt(
    string $message,
    string $additional_data,
    string $nonce,
    string $key,
): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_auth(string $message, string $key): string {}

function sodium_crypto_auth_keygen(): string {}

function sodium_crypto_kx_keypair(): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_kx_publickey(string $key_pair): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_kx_secretkey(string $key_pair): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_kx_seed_keypair(string $seed): string {}

/**
 * @return list<string>
 * @throws SodiumException
 */
function sodium_crypto_kx_server_session_keys(string $server_key_pair, string $client_key): array {}

function sodium_crypto_generichash_keygen(): string {}

/**
 * @return list<string>
 * @throws SodiumException
 */
function sodium_crypto_kx_client_session_keys(string $client_key_pair, string $server_key): array {}

/**
 * @throws SodiumException
 */
function sodium_crypto_kdf_derive_from_key(int $subkey_length, int $subkey_id, string $context, string $key): string {}

function sodium_crypto_kdf_keygen(): string {}

function sodium_crypto_shorthash_keygen(): string {}

function sodium_crypto_stream_keygen(): string {}

/**
 * @throws SodiumException
 */
function sodium_pad(string $string, int $block_size): string {}

/**
 * @throws SodiumException
 */
function sodium_unpad(string $string, int $block_size): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_auth_verify(string $mac, string $message, string $key): bool {}

/**
 * @throws SodiumException
 */
function sodium_crypto_box(string $message, string $nonce, string $key_pair): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_box_keypair(): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_box_seed_keypair(string $seed): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_box_keypair_from_secretkey_and_publickey(string $secret_key, string $public_key): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_box_open(string $ciphertext, string $nonce, string $key_pair): string|false {}

/**
 * @throws SodiumException
 */
function sodium_crypto_box_publickey(string $key_pair): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_box_publickey_from_secretkey(string $secret_key): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_box_seal(string $message, string $public_key): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_box_seal_open(string $ciphertext, string $key_pair): string|false {}

/**
 * @throws SodiumException
 */
function sodium_crypto_box_secretkey(string $key_pair): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_generichash(string $message, string $key = '', int $length = 32): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_generichash_init(string $key = '', int $length = 32): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_generichash_update(string &$state, string $message): bool {}

/**
 * @throws SodiumException
 */
function sodium_crypto_generichash_final(string &$state, int $length = 32): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_pwhash(
    int $length,
    string $password,
    string $salt,
    int $opslimit,
    int $memlimit,
    int $algo = SODIUM_CRYPTO_PWHASH_ALG_DEFAULT,
): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_pwhash_str(string $password, int $opslimit, int $memlimit): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_pwhash_str_verify(string $hash, string $password): bool {}

/**
 * @throws SodiumException
 */
function sodium_crypto_pwhash_scryptsalsa208sha256(
    int $length,
    string $password,
    string $salt,
    int $opslimit,
    int $memlimit,
): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_pwhash_scryptsalsa208sha256_str(string $password, int $opslimit, int $memlimit): string {}

function sodium_crypto_pwhash_scryptsalsa208sha256_str_verify(string $hash, string $password): bool {}

/**
 * @throws SodiumException
 */
function sodium_crypto_scalarmult(string $n, string $p): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_secretbox(string $message, string $nonce, string $key): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_secretbox_open(string $ciphertext, string $nonce, string $key): string|false {}

/**
 * @throws SodiumException
 */
function sodium_crypto_shorthash(string $message, string $key): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_sign(string $message, string $secret_key): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_sign_detached(string $message, string $secret_key): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_sign_ed25519_pk_to_curve25519(string $public_key): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_sign_ed25519_sk_to_curve25519(string $secret_key): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_sign_keypair(): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_sign_keypair_from_secretkey_and_publickey(string $secret_key, string $public_key): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_sign_open(string $signed_message, string $public_key): string|false {}

/**
 * @throws SodiumException
 */
function sodium_crypto_sign_publickey(string $key_pair): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_sign_secretkey(string $key_pair): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_sign_publickey_from_secretkey(string $secret_key): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_sign_seed_keypair(string $seed): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_sign_verify_detached(string $signature, string $message, string $public_key): bool {}

/**
 * @throws SodiumException
 */
function sodium_crypto_stream(int $length, string $nonce, string $key): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_stream_xor(string $message, string $nonce, string $key): string {}

/**
 * @throws SodiumException
 */
function sodium_bin2hex(string $string): string {}

/**
 * @throws SodiumException
 */
function sodium_compare(string $string1, string $string2): int {}

/**
 * @throws SodiumException
 */
function sodium_hex2bin(string $string, string $ignore = ''): string {}

/**
 * @throws SodiumException
 */
function sodium_increment(string &$string): void {}

/**
 * @throws SodiumException
 */
function sodium_add(string &$string1, string $string2): void {}

/**
 * @throws SodiumException
 */
function sodium_memcmp(string $string1, string $string2): int {}

/**
 * @throws SodiumException
 */
function sodium_memzero(string &$string): void {}

/**
 * @throws SodiumException
 */
function sodium_crypto_scalarmult_base(string $secret_key): string {}

function sodium_crypto_secretbox_keygen(): string {}

function sodium_crypto_aead_aes256gcm_keygen(): string {}

function sodium_crypto_aead_chacha20poly1305_keygen(): string {}

function sodium_crypto_aead_chacha20poly1305_ietf_keygen(): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_aead_xchacha20poly1305_ietf_decrypt(
    string $ciphertext,
    string $additional_data,
    string $nonce,
    string $key,
): string|false {}

/**
 * @throws SodiumException
 */
function sodium_crypto_aead_xchacha20poly1305_ietf_encrypt(
    string $message,
    string $additional_data,
    string $nonce,
    string $key,
): string {}

function sodium_crypto_aead_xchacha20poly1305_ietf_keygen(): string {}

function sodium_crypto_pwhash_str_needs_rehash(string $password, int $opslimit, int $memlimit): bool {}

function sodium_crypto_secretstream_xchacha20poly1305_keygen(): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_secretstream_xchacha20poly1305_init_push(string $key): array {}

function sodium_crypto_secretstream_xchacha20poly1305_push(
    string &$state,
    string $message,
    string $additional_data = '',
    int $tag = SODIUM_CRYPTO_SECRETSTREAM_XCHACHA20POLY1305_TAG_MESSAGE,
): string {}

/**
 * @throws SodiumException
 */
function sodium_crypto_secretstream_xchacha20poly1305_init_pull(string $header, string $key): string {}

function sodium_crypto_secretstream_xchacha20poly1305_pull(
    string &$state,
    string $ciphertext,
    string $additional_data = '',
): array|false {}

/**
 * @throws SodiumException
 */
function sodium_crypto_secretstream_xchacha20poly1305_rekey(string &$state): void {}

/**
 * @throws SodiumException
 */
function sodium_bin2base64(string $string, int $id): string {}

/**
 * @throws SodiumException
 */
function sodium_base642bin(string $string, int $id, string $ignore = ''): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_ipcrypt_keygen(): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_ipcrypt_encrypt(string $ip, string $key): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_ipcrypt_decrypt(string $encrypted_ip, string $key): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_ipcrypt_nd_keygen(): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_ipcrypt_nd_encrypt(string $ip, string $key): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_ipcrypt_nd_decrypt(string $ciphertext_hex, string $key): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_ipcrypt_ndx_keygen(): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_ipcrypt_ndx_encrypt(string $ip, string $key): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_ipcrypt_ndx_decrypt(string $ciphertext_hex, string $key): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_ipcrypt_pfx_keygen(): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_ipcrypt_pfx_encrypt(string $ip, string $key): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_ipcrypt_pfx_decrypt(string $encrypted_ip, string $key): string {}

#[Mago\AvailableSince(80600)]
function sodium_bin2ip(string $bin): string {}

#[Mago\AvailableSince(80600)]
function sodium_ip2bin(string $ip): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_xof_shake128(int $length, string $message): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_xof_shake128_init(?int $domain = null): SodiumCryptoXofShake128State {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_xof_shake128_update(SodiumCryptoXofShake128State $state, string $message): void {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_xof_shake128_squeeze(SodiumCryptoXofShake128State $state, int $length): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_xof_shake256(int $length, string $message): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_xof_shake256_init(?int $domain = null): SodiumCryptoXofShake256State {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_xof_shake256_update(SodiumCryptoXofShake256State $state, string $message): void {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_xof_shake256_squeeze(SodiumCryptoXofShake256State $state, int $length): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_xof_turboshake128(int $length, string $message): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_xof_turboshake128_init(?int $domain = null): SodiumCryptoXofTurboshake128State {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_xof_turboshake128_update(SodiumCryptoXofTurboshake128State $state, string $message): void {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_xof_turboshake128_squeeze(SodiumCryptoXofTurboshake128State $state, int $length): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_xof_turboshake256(int $length, string $message): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_xof_turboshake256_init(?int $domain = null): SodiumCryptoXofTurboshake256State {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_xof_turboshake256_update(SodiumCryptoXofTurboshake256State $state, string $message): void {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_xof_turboshake256_squeeze(SodiumCryptoXofTurboshake256State $state, int $length): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_kem_keypair(): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_kem_seed_keypair(string $seed): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_kem_secretkey(string $key_pair): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_kem_publickey(string $key_pair): string {}

/**
 * @return list<string>
 */
#[Mago\AvailableSince(80600)]
function sodium_crypto_kem_enc(string $public_key): array {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_kem_dec(string $ciphertext, string $secret_key): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_kem_mlkem768_keypair(): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_kem_mlkem768_seed_keypair(string $seed): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_kem_mlkem768_secretkey(string $key_pair): string {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_kem_mlkem768_publickey(string $key_pair): string {}

/**
 * @return list<string>
 */
#[Mago\AvailableSince(80600)]
function sodium_crypto_kem_mlkem768_enc(string $public_key): array {}

#[Mago\AvailableSince(80600)]
function sodium_crypto_kem_mlkem768_dec(string $ciphertext, string $secret_key): string {}

const SODIUM_CRYPTO_AEAD_AES256GCM_KEYBYTES = 32;

const SODIUM_CRYPTO_AEAD_AES256GCM_NSECBYTES = 0;

const SODIUM_CRYPTO_AEAD_AES256GCM_NPUBBYTES = 12;

const SODIUM_CRYPTO_AEAD_AES256GCM_ABYTES = 16;

const SODIUM_CRYPTO_AEAD_CHACHA20POLY1305_KEYBYTES = 32;

const SODIUM_CRYPTO_AEAD_CHACHA20POLY1305_NSECBYTES = 0;

const SODIUM_CRYPTO_AEAD_CHACHA20POLY1305_NPUBBYTES = 8;

const SODIUM_CRYPTO_AEAD_CHACHA20POLY1305_ABYTES = 16;

const SODIUM_CRYPTO_AEAD_CHACHA20POLY1305_IETF_KEYBYTES = 32;

const SODIUM_CRYPTO_AEAD_CHACHA20POLY1305_IETF_NSECBYTES = 0;

const SODIUM_CRYPTO_AEAD_CHACHA20POLY1305_IETF_NPUBBYTES = 12;

const SODIUM_CRYPTO_AEAD_CHACHA20POLY1305_IETF_ABYTES = 16;

const SODIUM_CRYPTO_AEAD_XCHACHA20POLY1305_IETF_KEYBYTES = 32;

const SODIUM_CRYPTO_AEAD_XCHACHA20POLY1305_IETF_NSECBYTES = 0;

const SODIUM_CRYPTO_AEAD_XCHACHA20POLY1305_IETF_NPUBBYTES = 24;

const SODIUM_CRYPTO_AEAD_XCHACHA20POLY1305_IETF_ABYTES = 16;

const SODIUM_CRYPTO_SECRETSTREAM_XCHACHA20POLY1305_ABYTES = 17;

const SODIUM_CRYPTO_SECRETSTREAM_XCHACHA20POLY1305_HEADERBYTES = 24;

const SODIUM_CRYPTO_SECRETSTREAM_XCHACHA20POLY1305_KEYBYTES = 32;

const SODIUM_CRYPTO_SECRETSTREAM_XCHACHA20POLY1305_MESSAGEBYTES_MAX = 274877906816;

const SODIUM_CRYPTO_SECRETSTREAM_XCHACHA20POLY1305_TAG_MESSAGE = 0;

const SODIUM_CRYPTO_SECRETSTREAM_XCHACHA20POLY1305_TAG_PUSH = 1;

const SODIUM_CRYPTO_SECRETSTREAM_XCHACHA20POLY1305_TAG_REKEY = 2;

const SODIUM_CRYPTO_SECRETSTREAM_XCHACHA20POLY1305_TAG_FINAL = 3;

const SODIUM_CRYPTO_PWHASH_ALG_ARGON2ID13 = 2;

const SODIUM_BASE64_VARIANT_ORIGINAL = 1;

const SODIUM_BASE64_VARIANT_ORIGINAL_NO_PADDING = 3;

const SODIUM_BASE64_VARIANT_URLSAFE = 5;

const SODIUM_BASE64_VARIANT_URLSAFE_NO_PADDING = 7;

const SODIUM_CRYPTO_AUTH_BYTES = 32;

const SODIUM_CRYPTO_AUTH_KEYBYTES = 32;

const SODIUM_CRYPTO_BOX_SEALBYTES = 48;

const SODIUM_CRYPTO_BOX_SECRETKEYBYTES = 32;

const SODIUM_CRYPTO_BOX_PUBLICKEYBYTES = 32;

const SODIUM_CRYPTO_BOX_KEYPAIRBYTES = 64;

const SODIUM_CRYPTO_BOX_MACBYTES = 16;

const SODIUM_CRYPTO_BOX_NONCEBYTES = 24;

const SODIUM_CRYPTO_BOX_SEEDBYTES = 32;

const SODIUM_CRYPTO_KX_PUBLICKEYBYTES = 32;

const SODIUM_CRYPTO_KX_SECRETKEYBYTES = 32;

const SODIUM_CRYPTO_GENERICHASH_BYTES = 32;

const SODIUM_CRYPTO_GENERICHASH_BYTES_MIN = 16;

const SODIUM_CRYPTO_GENERICHASH_BYTES_MAX = 64;

const SODIUM_CRYPTO_GENERICHASH_KEYBYTES = 32;

const SODIUM_CRYPTO_GENERICHASH_KEYBYTES_MIN = 16;

const SODIUM_CRYPTO_GENERICHASH_KEYBYTES_MAX = 64;

const SODIUM_CRYPTO_PWHASH_SCRYPTSALSA208SHA256_SALTBYTES = 32;

const SODIUM_CRYPTO_PWHASH_SCRYPTSALSA208SHA256_STRPREFIX = '$7$';

const SODIUM_CRYPTO_PWHASH_SCRYPTSALSA208SHA256_OPSLIMIT_INTERACTIVE = 524288;

const SODIUM_CRYPTO_PWHASH_SCRYPTSALSA208SHA256_MEMLIMIT_INTERACTIVE = 16777216;

const SODIUM_CRYPTO_PWHASH_SCRYPTSALSA208SHA256_OPSLIMIT_SENSITIVE = 33554432;

const SODIUM_CRYPTO_PWHASH_SCRYPTSALSA208SHA256_MEMLIMIT_SENSITIVE = 1073741824;

const SODIUM_CRYPTO_SCALARMULT_BYTES = 32;

const SODIUM_CRYPTO_SCALARMULT_SCALARBYTES = 32;

const SODIUM_CRYPTO_SHORTHASH_BYTES = 8;

const SODIUM_CRYPTO_SHORTHASH_KEYBYTES = 16;

const SODIUM_CRYPTO_SECRETBOX_KEYBYTES = 32;

const SODIUM_CRYPTO_SECRETBOX_MACBYTES = 16;

const SODIUM_CRYPTO_SECRETBOX_NONCEBYTES = 24;

const SODIUM_CRYPTO_SIGN_BYTES = 64;

const SODIUM_CRYPTO_SIGN_SEEDBYTES = 32;

const SODIUM_CRYPTO_SIGN_PUBLICKEYBYTES = 32;

const SODIUM_CRYPTO_SIGN_SECRETKEYBYTES = 64;

const SODIUM_CRYPTO_SIGN_KEYPAIRBYTES = 96;

const SODIUM_CRYPTO_STREAM_KEYBYTES = 32;

const SODIUM_CRYPTO_STREAM_NONCEBYTES = 24;

const SODIUM_CRYPTO_PWHASH_OPSLIMIT_INTERACTIVE = 2;

const SODIUM_CRYPTO_PWHASH_MEMLIMIT_INTERACTIVE = 67108864;

const SODIUM_CRYPTO_PWHASH_OPSLIMIT_MODERATE = 3;

const SODIUM_CRYPTO_PWHASH_MEMLIMIT_MODERATE = 268435456;

const SODIUM_CRYPTO_PWHASH_OPSLIMIT_SENSITIVE = 4;

const SODIUM_CRYPTO_PWHASH_MEMLIMIT_SENSITIVE = 1073741824;

const SODIUM_LIBRARY_VERSION = '1.0.19';

const SODIUM_LIBRARY_MAJOR_VERSION = 26;

const SODIUM_LIBRARY_MINOR_VERSION = 1;

const SODIUM_CRYPTO_KDF_BYTES_MIN = 16;

const SODIUM_CRYPTO_KDF_BYTES_MAX = 64;

const SODIUM_CRYPTO_KDF_CONTEXTBYTES = 8;

const SODIUM_CRYPTO_KDF_KEYBYTES = 32;

const SODIUM_CRYPTO_KX_SEEDBYTES = 32;

const SODIUM_CRYPTO_KX_SESSIONKEYBYTES = 32;

const SODIUM_CRYPTO_KX_KEYPAIRBYTES = 64;

const SODIUM_CRYPTO_PWHASH_ALG_ARGON2I13 = 1;

const SODIUM_CRYPTO_PWHASH_ALG_DEFAULT = 2;

const SODIUM_CRYPTO_PWHASH_SALTBYTES = 16;

const SODIUM_CRYPTO_PWHASH_STRPREFIX = '$argon2id$';

#[Mago\AvailableSince(80100)]
const SODIUM_CRYPTO_STREAM_XCHACHA20_NONCEBYTES = 24;

#[Mago\AvailableSince(80100)]
const SODIUM_CRYPTO_STREAM_XCHACHA20_KEYBYTES = 32;

#[Mago\AvailableSince(80100)]
const SODIUM_CRYPTO_SCALARMULT_RISTRETTO255_BYTES = 32;

#[Mago\AvailableSince(80100)]
const SODIUM_CRYPTO_SCALARMULT_RISTRETTO255_SCALARBYTES = 32;

#[Mago\AvailableSince(80100)]
const SODIUM_CRYPTO_CORE_RISTRETTO255_BYTES = 32;

#[Mago\AvailableSince(80100)]
const SODIUM_CRYPTO_CORE_RISTRETTO255_HASHBYTES = 64;

#[Mago\AvailableSince(80100)]
const SODIUM_CRYPTO_CORE_RISTRETTO255_SCALARBYTES = 32;

#[Mago\AvailableSince(80100)]
const SODIUM_CRYPTO_CORE_RISTRETTO255_NONREDUCEDSCALARBYTES = 64;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_IPCRYPT_BYTES = 16;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_IPCRYPT_KEYBYTES = 16;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_IPCRYPT_ND_KEYBYTES = 16;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_IPCRYPT_ND_TWEAKBYTES = 8;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_IPCRYPT_ND_INPUTBYTES = 16;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_IPCRYPT_ND_OUTPUTBYTES = 24;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_IPCRYPT_NDX_KEYBYTES = 32;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_IPCRYPT_NDX_TWEAKBYTES = 16;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_IPCRYPT_NDX_INPUTBYTES = 16;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_IPCRYPT_NDX_OUTPUTBYTES = 32;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_IPCRYPT_PFX_KEYBYTES = 32;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_IPCRYPT_PFX_BYTES = 16;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_XOF_SHAKE128_BLOCKBYTES = 168;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_XOF_SHAKE128_STATEBYTES = 256;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_XOF_SHAKE256_BLOCKBYTES = 136;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_XOF_SHAKE256_STATEBYTES = 256;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_XOF_TURBOSHAKE128_BLOCKBYTES = 168;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_XOF_TURBOSHAKE128_STATEBYTES = 256;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_XOF_TURBOSHAKE256_BLOCKBYTES = 136;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_XOF_TURBOSHAKE256_STATEBYTES = 256;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_KEM_PUBLICKEYBYTES = 1216;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_KEM_SECRETKEYBYTES = 32;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_KEM_CIPHERTEXTBYTES = 1120;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_KEM_SHAREDSECRETBYTES = 32;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_KEM_SEEDBYTES = 32;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_KEM_KEYPAIRBYTES = 1248;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_KEM_MLKEM768_PUBLICKEYBYTES = 1184;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_KEM_MLKEM768_SECRETKEYBYTES = 2400;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_KEM_MLKEM768_CIPHERTEXTBYTES = 1088;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_KEM_MLKEM768_SHAREDSECRETBYTES = 32;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_KEM_MLKEM768_SEEDBYTES = 64;

#[Mago\AvailableSince(80600)]
const SODIUM_CRYPTO_KEM_MLKEM768_KEYPAIRBYTES = 3584;
