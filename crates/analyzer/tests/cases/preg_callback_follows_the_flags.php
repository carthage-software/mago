<?php

declare(strict_types=1);

function offsets_reach_the_callback(string $subject): ?string
{
    return preg_replace_callback(
        '/[a-z]+/',
        static function (array $match): string {
            [$text, $offset] = $match[0];

            return $text . '@' . $offset;
        },
        $subject,
        flags: PREG_OFFSET_CAPTURE,
    );
}

/** @param array<array{string, int}> $match */
function first_offset(array $match): string
{
    return (string) ($match[0][1] ?? 0);
}

function typed_callback_gets_offsets(string $subject): ?string
{
    return preg_replace_callback('/[a-z]+/', first_offset(...), $subject, flags: PREG_OFFSET_CAPTURE);
}

function unmatched_group_is_null(string $subject): ?string
{
    return preg_replace_callback(
        '/(a)|(b)/',
        static function (array $match): string {
            if (array_key_exists(1, $match) && $match[1] === null) {
                return strtoupper($match[0]);
            }

            return $match[0];
        },
        $subject,
        flags: PREG_UNMATCHED_AS_NULL,
    );
}

function plain_call_gets_strings(string $subject): ?string
{
    return preg_replace_callback(
        '/[a-z]+/',
        static fn(array $match): string => strtoupper($match[0] ?? ''),
        $subject,
    );
}

function callbacks_by_pattern(string $subject): ?string
{
    return preg_replace_callback_array(
        [
            '/[a-z]+/' => static function (array $match): string {
                [$text, $offset] = $match[0];

                return $text . '@' . $offset;
            },
        ],
        $subject,
        flags: PREG_OFFSET_CAPTURE,
    );
}

function plain_callbacks_by_pattern(string $subject): ?string
{
    return preg_replace_callback_array(
        ['/[a-z]+/' => static fn(array $match): string => strtoupper($match[0] ?? '')],
        $subject,
    );
}
