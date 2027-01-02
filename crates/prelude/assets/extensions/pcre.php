<?php

const PREG_PATTERN_ORDER = 1;

const PREG_JIT_STACKLIMIT_ERROR = 6;

const PREG_SET_ORDER = 2;

const PREG_OFFSET_CAPTURE = 256;

const PREG_SPLIT_NO_EMPTY = 1;

const PREG_SPLIT_DELIM_CAPTURE = 2;

const PREG_SPLIT_OFFSET_CAPTURE = 4;

const PREG_GREP_INVERT = 1;

const PREG_NO_ERROR = 0;

const PREG_INTERNAL_ERROR = 1;

const PREG_BACKTRACK_LIMIT_ERROR = 2;

const PREG_RECURSION_LIMIT_ERROR = 3;

const PREG_BAD_UTF8_ERROR = 4;

const PREG_BAD_UTF8_OFFSET_ERROR = 5;

#[Mago\AvailableSince(80000)]
const PREG_UNMATCHED_AS_NULL = 512;

const PCRE_VERSION = '8.31 2012-07-06';

const PCRE_VERSION_MAJOR = 10;

const PCRE_VERSION_MINOR = 42;

const PCRE_JIT_SUPPORT = true;

/**
 * @param-out (
 *     $flags is 256 ? array<array{string, int<-1, max>}> : (
 *     $flags is 512 ? array{0?: string, ...<array-key, null|string>} : (
 *     $flags is 768 ? array{0?: array{string, non-negative-int}, ...<array-key, array{null|string, int<-1, max>}>} :
 *     array<string>
 * ))) $matches
 *
 * @return 0|1|false
 *
 * @pure
 */
function preg_match(string $pattern, string $subject, &$matches = [], int $flags = 0, int $offset = 0): int|false {}

/**
 * @param-out (
 *     $flags is 0|1 ? array<list<string>> : (
 *     $flags is 2 ? list<array<string>> : (
 *     $flags is 256|257 ? array<list<array{string, int<-1, max>}>> : (
 *     $flags is 258 ? list<array<array{string, int<-1, max>}>> : (
 *     $flags is 512|513 ? array<list<null|string>> : (
 *     $flags is 514 ? list<array<null|string>> : (
 *     $flags is 768|769 ? array<list<array{null|string, int<-1, max>}>> : (
 *     $flags is 770 ? list<array<array{null|string, int<-1, max>}>> :
 *     array<array<mixed>>
 * )))))))) $matches
 *
 * @return non-negative-int|false
 *
 * @pure
 */
function preg_match_all(string $pattern, string $subject, &$matches = null, int $flags = 0, int $offset = 0): int|false {}

/**
 * @template K of array-key
 *
 * @param string|array<string> $pattern
 * @param string|array<string> $replacement
 * @param string|array<K, scalar|Stringable|null> $subject
 *
 * @param-out non-negative-int $count
 *
 * @return ($subject is string ? string|null : array<K, string>|null)
 *
 * @pure
 */
function preg_replace(
    array|string $pattern,
    array|string $replacement,
    array|string $subject,
    int $limit = -1,
    &$count = null,
): array|string|null {}

/**
 * @param string|array<string> $pattern
 * @param (callable((
 *     $flags is 256 ? array{0: array{string, non-negative-int}, ...<array-key, array{string, int<-1, max>}>} : (
 *     $flags is 512 ? array{0: string, ...<array-key, null|string>} : (
 *     $flags is 768 ? array{0: array{string, non-negative-int}, ...<array-key, array{null|string, int<-1, max>}>} :
 *     array<string>
 * )))): (scalar|Stringable|null|resource)) $callback
 * @param string|array<string> $subject
 *
 * @param-out non-negative-int $count
 *
 * @return ($subject is string ? string|null : array<string>|null)
 */
function preg_replace_callback(
    array|string $pattern,
    callable $callback,
    array|string $subject,
    int $limit = -1,
    &$count = null,
    int $flags = 0,
): array|string|null {}

/**
 * @param array<string, (callable((
 *     $flags is 256 ? array{0: array{string, non-negative-int}, ...<array-key, array{string, int<-1, max>}>} : (
 *     $flags is 512 ? array{0: string, ...<array-key, null|string>} : (
 *     $flags is 768 ? array{0: array{string, non-negative-int}, ...<array-key, array{null|string, int<-1, max>}>} :
 *     array<string>
 * )))): (scalar|Stringable|null|resource))> $pattern
 * @param string|array<string> $subject
 *
 * @param-out non-negative-int $count
 *
 * @return ($subject is string ? string|null : array<string>|null)
 */
function preg_replace_callback_array(
    array $pattern,
    array|string $subject,
    int $limit = -1,
    &$count = null,
    int $flags = 0,
): array|string|null {}

/**
 * @template K of array-key
 *
 * @param string|array<string> $pattern
 * @param string|array<string> $replacement
 * @param string|array<K, string> $subject
 *
 * @param-out non-negative-int $count
 *
 * @return ($subject is string ? string|null : array<K, string>)
 */
function preg_filter(
    array|string $pattern,
    array|string $replacement,
    array|string $subject,
    int $limit = -1,
    &$count = null,
): array|string|null {}

/**
 * @return (
 *     $flags is 5|7 ? list<array{non-empty-string, int<0, max>}>|false : (
 *     $flags is 4|6 ? non-empty-list<array{string, int<0, max>}>|false : (
 *     $flags is 1|3 ? list<non-empty-string>|false :
 *     non-empty-list<string>|false
 * )))
 *
 * @pure
 */
function preg_split(string $pattern, string $subject, int $limit = -1, int $flags = 0): array|false {}

/**
 * @return ($str is non-empty-string ? non-empty-string : string)
 *
 * @pure
 */
function preg_quote(string $str, ?string $delimiter = null): string {}

/**
 * @template K of array-key
 * @template V
 *
 * @param array<K, V> $array
 *
 * @return array<K, V>|false
 *
 * @pure
 */
function preg_grep(string $pattern, array $array, int $flags = 0): array|false {}

function preg_last_error(): int {}

#[Mago\AvailableSince(80000)]
function preg_last_error_msg(): string {}
