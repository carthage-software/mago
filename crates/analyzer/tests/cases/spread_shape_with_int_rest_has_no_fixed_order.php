<?php

declare(strict_types=1);

/**
 * @param non-empty-list<int|string> $values
 */
function spread_shape_with_int_rest_takes_values(array $values): void
{
    echo count($values);
}

/**
 * @param list{int|string, ...<string>} $values
 */
function spread_shape_with_int_rest_takes_strings_after_first(array $values): void
{
    echo count($values);
}

/**
 * @param array{5: int, ...<int, string>} $values
 */
function spread_shape_with_int_rest_has_no_fixed_order(array $values): void
{
    spread_shape_with_int_rest_takes_values([...$values]);
    spread_shape_with_int_rest_takes_strings_after_first([...$values]); // @mago-expect analysis:possibly-invalid-argument
}
