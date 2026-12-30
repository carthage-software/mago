<?php

const MB_CASE_UPPER = 0;

const MB_CASE_LOWER = 1;

const MB_CASE_TITLE = 2;

#[Mago\AvailableSince(70300)]
const MB_CASE_FOLD = 3;

#[Mago\AvailableSince(70300)]
const MB_CASE_UPPER_SIMPLE = 4;

#[Mago\AvailableSince(70300)]
const MB_CASE_LOWER_SIMPLE = 5;

#[Mago\AvailableSince(70300)]
const MB_CASE_TITLE_SIMPLE = 6;

#[Mago\AvailableSince(70300)]
const MB_CASE_FOLD_SIMPLE = 7;

#[Deprecated(since: '8.6', message: 'because the underlying library is no longer maintained')]
const MB_ONIGURUMA_VERSION = '6.9.9';

/**
 * @pure
 */
function mb_convert_case(string $string, int $mode, ?string $encoding = null): string {}

/**
 * @return ($string is non-empty-string ? non-empty-uppercase-string : '')
 *
 * @pure
 */
function mb_strtoupper(string $string, ?string $encoding = null): string {}

/**
 * @return ($string is non-empty-string ? non-empty-lowercase-string : '')
 *
 * @pure
 */
function mb_strtolower(string $string, ?string $encoding = null): string {}

function mb_language(?string $language = null): string|bool {}

/**
 * @return ($encoding is null ? string : true)
 */
function mb_internal_encoding(?string $encoding = null): string|bool {}

/**
 * @param 'G'|'P'|'C'|'S'|'L'|'I'|null $type
 *
 * @return ($type is 'G'|'P'|'C'|'S'|'L'|null ? string|false : list<string>|false)
 */
function mb_http_input(?string $type = null): array|string|false {}

/**
 * @return ($encoding is null ? string : bool)
 */
function mb_http_output(?string $encoding = null): string|bool {}

/**
 * @return ($encoding is null ? list<string> : bool)
 */
function mb_detect_order(array|string|null $encoding = null): array|true {}

/**
 * @return ($substitute_character is null ? string|int : bool)
 */
function mb_substitute_character(string|int|null $substitute_character = null): string|int|bool {}

/**
 * @param-out array<array-key, string|array<array-key, string|array<array-key, mixed>>> $result
 *
 * @pure
 */
function mb_parse_str(string $string, &$result): bool {}

/**
 * @pure
 */
function mb_output_handler(string $string, int $status): string {}

/**
 * @pure
 */
function mb_preferred_mime_name(string $encoding): string|false {}

/**
 * @return int<0, max>
 *
 * @pure
 */
function mb_strlen(string $string, ?string $encoding = null): int {}

/**
 * @return int<0,max>|false
 *
 * @pure
 */
function mb_strpos(string $haystack, string $needle, int $offset = 0, ?string $encoding = null): int|false {}

/**
 * @return int<0,max>|false
 *
 * @pure
 */
function mb_strrpos(string $haystack, string $needle, int $offset = 0, ?string $encoding = null): int|false {}

/**
 * @return int<0,max>|false
 *
 * @pure
 */
function mb_stripos(string $haystack, string $needle, int $offset = 0, ?string $encoding = null): int|false {}

/**
 * @return int<0,max>|false
 *
 * @pure
 */
function mb_strripos(string $haystack, string $needle, int $offset = 0, ?string $encoding = null): int|false {}

/**
 * @pure
 */
function mb_strstr(
    string $haystack,
    string $needle,
    bool $before_needle = false,
    ?string $encoding = null,
): string|false {}

/**
 * @pure
 */
function mb_strrchr(
    string $haystack,
    string $needle,
    bool $before_needle = false,
    ?string $encoding = null,
): string|false {}

/**
 * @pure
 */
function mb_stristr(
    string $haystack,
    string $needle,
    bool $before_needle = false,
    ?string $encoding = null,
): string|false {}

/**
 * @pure
 */
function mb_strrichr(
    string $haystack,
    string $needle,
    bool $before_needle = false,
    ?string $encoding = null,
): string|false {}

/**
 * @pure
 */
function mb_substr_count(string $haystack, string $needle, ?string $encoding = null): int {}

/**
 * @pure
 */
function mb_substr(string $string, int $start, ?int $length = null, ?string $encoding = null): string {}

/**
 * @pure
 */
function mb_strcut(string $string, int $start, ?int $length = null, ?string $encoding = null): string {}

/**
 * @pure
 */
function mb_strwidth(string $string, ?string $encoding = null): int {}

/**
 * @pure
 */
function mb_strimwidth(
    string $string,
    int $start,
    int $width,
    string $trim_marker = '',
    ?string $encoding = null,
): string {}

/**
 * @param string|array $string
 * @param string|array<string>|null $from_encoding
 *
 * @return ($string is string ? string|false : array|false)
 *
 * @pure
 */
function mb_convert_encoding(
    array|string $string,
    string $to_encoding,
    array|string|null $from_encoding = null,
): array|string|false {}

/**
 * @param string|array<string>|null $encodings
 *
 * @pure
 */
function mb_detect_encoding(string $string, array|string|null $encodings = null, bool $strict = false): string|false {}

/**
 * @return list<string>
 *
 * @pure
 */
function mb_list_encodings(): array {}

/**
 * @return list<string>
 *
 * @pure
 */
function mb_encoding_aliases(string $encoding): array {}

/**
 * @pure
 */
function mb_convert_kana(string $string, string $mode = 'KV', ?string $encoding = null): string {}

/**
 * @pure
 */
function mb_encode_mimeheader(
    string $string,
    ?string $charset = null,
    ?string $transfer_encoding = null,
    string $newline = "\r\n",
    int $indent = 0,
): string {}

/**
 * @pure
 */
function mb_decode_mimeheader(string $string): string {}

/**
 * @param string|string[] $from_encoding
 */
function mb_convert_variables(
    string $to_encoding,
    array|string $from_encoding,
    string|array|object &$var,
    string|array|object &...$vars,
): string|false {}

/**
 * @param int[] $map
 *
 * @pure
 */
function mb_encode_numericentity(string $string, array $map, ?string $encoding = null, bool $hex = false): string {}

/**
 * @param int[] $map
 *
 * @pure
 */
function mb_decode_numericentity(string $string, array $map, ?string $encoding = null): string {}

function mb_send_mail(
    string $to,
    string $subject,
    string $message,
    array|string $additional_headers = [],
    ?string $additional_params = null,
): bool {}

/**
 * @return string|int|false|null|array{
 *     internal_encoding: string,
 *     http_input: string,
 *     http_output: string,
 *     http_output_conv_mimetypes: string,
 *     mail_charset: string,
 *     mail_header_encoding: string,
 *     mail_body_encoding: string,
 *     illegal_chars: string,
 *     encoding_translation: string,
 *     language: string,
 *     detect_order: string,
 *     substitute_character: string,
 *     strict_detection: string
 * }
 *
 * @pure
 */
function mb_get_info(string $type = 'all'): array|string|int|false|null {}

/**
 * @param string|array|null $value
 *
 * @pure
 */
function mb_check_encoding(array|string|null $value = null, ?string $encoding = null): bool {}

#[Deprecated(since: '8.6', message: 'because the underlying library is no longer maintained')]
function mb_regex_encoding(?string $encoding = null): string|bool {}

#[Deprecated(since: '8.6', message: 'because the underlying library is no longer maintained')]
function mb_regex_set_options(?string $options = null): string {}

/**
 * @param string[] &$matches
 */
#[Deprecated(since: '8.6', message: 'because the underlying library is no longer maintained')]
function mb_ereg(string $pattern, string $string, &$matches = null): bool {}

/**
 * @param string[] &$matches
 */
#[Deprecated(since: '8.6', message: 'because the underlying library is no longer maintained')]
function mb_eregi(string $pattern, string $string, &$matches = null): bool {}

/**
 * @pure
 */
#[Deprecated(since: '8.6', message: 'because the underlying library is no longer maintained')]
function mb_ereg_replace(
    string $pattern,
    string $replacement,
    string $string,
    ?string $options = null,
): string|false|null {}

#[Deprecated(since: '8.6', message: 'because the underlying library is no longer maintained')]
function mb_ereg_replace_callback(
    string $pattern,
    callable $callback,
    string $string,
    ?string $options = null,
): string|false|null {}

/**
 * @pure
 */
#[Deprecated(since: '8.6', message: 'because the underlying library is no longer maintained')]
function mb_eregi_replace(
    string $pattern,
    string $replacement,
    string $string,
    ?string $options = null,
): string|false|null {}

/**
 * @return string[]|false
 * @pure
 */
#[Deprecated(since: '8.6', message: 'because the underlying library is no longer maintained')]
function mb_split(string $pattern, string $string, int $limit = -1): array|false {}

/**
 * @pure
 */
#[Deprecated(since: '8.6', message: 'because the underlying library is no longer maintained')]
function mb_ereg_match(string $pattern, string $string, ?string $options = null): bool {}

/**
 * @pure
 */
#[Deprecated(since: '8.6', message: 'because the underlying library is no longer maintained')]
function mb_ereg_search(?string $pattern = null, ?string $options = null): bool {}

/**
 * @return list<int>|false
 *
 * @pure
 */
#[Deprecated(since: '8.6', message: 'because the underlying library is no longer maintained')]
function mb_ereg_search_pos(?string $pattern = null, ?string $options = null): array|false {}

/**
 * @return list<string>|false
 *
 * @pure
 */
#[Deprecated(since: '8.6', message: 'because the underlying library is no longer maintained')]
function mb_ereg_search_regs(?string $pattern = null, ?string $options = null): array|false {}

#[Deprecated(since: '8.6', message: 'because the underlying library is no longer maintained')]
function mb_ereg_search_init(string $string, ?string $pattern = null, ?string $options = null): bool {}

/**
 * @return list<string>|false
 *
 * @pure
 */
#[Deprecated(since: '8.6', message: 'because the underlying library is no longer maintained')]
function mb_ereg_search_getregs(): array|false {}

/**
 * @pure
 */
#[Deprecated(since: '8.6', message: 'because the underlying library is no longer maintained')]
function mb_ereg_search_getpos(): int {}

/**
 * @pure
 */
#[Deprecated(since: '8.6', message: 'because the underlying library is no longer maintained')]
function mb_ereg_search_setpos(int $offset): bool {}

/**
 * @pure
 *
 * @ignore-falsable-return
 */
function mb_chr(int $codepoint, ?string $encoding = null): string|false {}

/**
 * @return int<0, max>|false
 *
 * @pure
 *
 * @ignore-falsable-return
 */
function mb_ord(string $string, ?string $encoding = null): int|false {}

/**
 * @pure
 */
function mb_scrub(string $string, ?string $encoding = null): string {}

/**
 * @pure
 * @deprecated
 */
#[Mago\AvailableUntil(70499)]
function mbereg_search_setpos($position) {}

/**
 * @return ($string is non-empty-string ? list<non-empty-string> : list<string>)
 *
 * @pure
 */
function mb_str_split(string $string, int $length = 1, ?string $encoding = null): array {}

#[Mago\AvailableSince(80300)]
function mb_str_pad(
    string $string,
    int $length,
    string $pad_string = ' ',
    int $pad_type = STR_PAD_RIGHT,
    ?string $encoding = null,
): string {}

#[Mago\AvailableSince(80400)]
function mb_ucfirst(string $string, ?string $encoding = null): string {}

#[Mago\AvailableSince(80400)]
function mb_lcfirst(string $string, ?string $encoding = null): string {}

#[Mago\AvailableSince(80400)]
function mb_trim(string $string, ?string $characters = null, ?string $encoding = null): string {}

#[Mago\AvailableSince(80400)]
function mb_ltrim(string $string, ?string $characters = null, ?string $encoding = null): string {}

#[Mago\AvailableSince(80400)]
function mb_rtrim(string $string, ?string $characters = null, ?string $encoding = null): string {}
