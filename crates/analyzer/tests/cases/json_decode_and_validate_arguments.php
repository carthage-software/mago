<?php

declare(strict_types=1);

/**
 * @param non-empty-string $json
 * @param positive-int $positive
 * @param int<0, 10> $from_zero
 * @param negative-int $negative
 * @param int<-5, 0> $up_to_zero
 * @param int<2147483648, max> $above_maximum
 */
function decode(
    string $json,
    string $maybe_empty,
    int $depth,
    int $positive,
    int $from_zero,
    int $negative,
    int $up_to_zero,
    int $above_maximum,
    mixed $unknown,
): void {
    /** @mago-expect analysis:invalid-argument */
    json_decode($json, null, 0);
    /** @mago-expect analysis:invalid-argument */
    json_decode('[]', null, -1);
    /** @mago-expect analysis:invalid-argument */
    json_decode(' ', depth: $negative);
    /** @mago-expect analysis:invalid-argument */
    json_decode($json, true, $up_to_zero);
    /** @mago-expect analysis:invalid-argument */
    json_decode($json, true, 2147483648);
    /** @mago-expect analysis:invalid-argument */
    json_decode($json, true, $above_maximum);
    /** @mago-expect analysis:invalid-argument */
    JSON_DECODE($json, true, 0);

    json_decode($json, null, $depth);
    json_decode($json, null, $positive);
    json_decode($json, null, $from_zero);
    json_decode($json, null, 1);
    json_decode($json, null, 2147483647);
    json_decode('', null, 0);
    json_decode($maybe_empty, null, 0);
    /** @mago-expect analysis:mixed-argument */
    json_decode($json, null, $unknown);
}

/**
 * @param non-empty-string $json
 * @param int<0, 10> $from_zero
 * @param int<1, 10> $small
 * @param int<1048577, max> $above_ignore
 */
function validate(
    string $json,
    string $maybe_empty,
    int $depth,
    int $flags,
    int $from_zero,
    int $small,
    int $above_ignore,
): void {
    /** @mago-expect analysis:invalid-argument */
    json_validate($json, 0);
    /** @mago-expect analysis:invalid-argument */
    json_validate('[]', 2147483648);
    /** @mago-expect analysis:invalid-argument */
    json_validate($json, 512, JSON_THROW_ON_ERROR);
    /** @mago-expect analysis:invalid-argument */
    json_validate($json, flags: $small);
    /** @mago-expect analysis:invalid-argument */
    json_validate('', 512, 1);
    /** @mago-expect analysis:invalid-argument */
    json_validate($maybe_empty, 512, $above_ignore);
    /** @mago-expect analysis:invalid-argument(2) */
    json_validate($json, -1, 1);

    json_validate($json, $depth, $flags);
    json_validate($json, 512, $from_zero);
    json_validate($json, 512, JSON_INVALID_UTF8_IGNORE);
    json_validate($json, 512, 0);
    json_validate($json, 1);
    json_validate('', 0);
    json_validate($maybe_empty, -1);
}
