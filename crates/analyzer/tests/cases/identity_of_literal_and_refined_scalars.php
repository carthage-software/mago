<?php

declare(strict_types=1);

/** @param lowercase-string $value */
function identity_takes_lowercase(string $value): void {}

/** @param numeric-string $value */
function identity_takes_numeric(string $value): void {}

/** @param non-falsy-string $value */
function identity_takes_non_falsy(string $value): void {}

/** @param int<0, 10> $value */
function identity_takes_small(int $value): void {}

/**
 * @param literal-string $literal
 * @param lowercase-string $lowercase
 * @param numeric-string $numeric
 * @param non-falsy-string $non_falsy
 * @param literal-int $literal_int
 * @param int<0, 10> $small
 */
function identity_of_literal_and_refined_scalars(
    string $literal,
    string $lowercase,
    string $numeric,
    string $non_falsy,
    int $literal_int,
    int $small,
): void {
    if ($literal === $lowercase) {
        identity_takes_lowercase($lowercase);
    }

    if ($literal === $numeric) {
        identity_takes_numeric($numeric);
    }

    if ($non_falsy === $literal) {
        identity_takes_non_falsy($non_falsy);
    }

    if ($literal_int === $small) {
        identity_takes_small($small);
    }
}
