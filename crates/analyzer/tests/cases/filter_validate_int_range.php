<?php

declare(strict_types=1);

/**
 * @return int<1, 10>|false
 */
function validate_literal_range(string $value): int|false
{
    return filter_var($value, FILTER_VALIDATE_INT, ['options' => ['min_range' => 1, 'max_range' => 10]]);
}

/**
 * @param int<1, 3>|int<8, 10> $minimum
 * @param 5|20 $maximum
 *
 * @return int<1, 20>|false
 */
function validate_union_range(string $value, int $minimum, int $maximum): int|false
{
    return filter_var($value, FILTER_VALIDATE_INT, ['options' => ['min_range' => $minimum, 'max_range' => $maximum]]);
}

/**
 * @return non-negative-int
 */
function validate_with_default(string $value): int
{
    return filter_var($value, FILTER_VALIDATE_INT, ['options' => ['min_range' => 1, 'default' => 0]]);
}

/**
 * @return int<5, 10>|false
 */
function validate_open_range(string $value): int|false
{
    // @mago-expect analysis:invalid-return-statement
    return filter_var($value, FILTER_VALIDATE_INT, ['options' => ['min_range' => 5]]);
}
