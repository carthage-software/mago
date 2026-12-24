<?php

declare(strict_types=1);

/**
 * @param list{0: string, 1?: string, 2?: 'x'} $values
 *
 * @return list{string}
 */
function list_missing_key_drops_later_keys(array $values): array
{
    if (isset($values[1])) {
        return ['x'];
    }

    return $values;
}

/**
 * @param list{0: string, 1?: string, ...<string>} $values
 *
 * @return list{string}
 */
function list_missing_key_drops_the_rest(array $values): array
{
    if (array_key_exists(1, $values)) {
        return ['x'];
    }

    return $values;
}

/**
 * @param list{0: string, 1?: ?string, 2?: 'x'} $values
 *
 * @return list{string}
 */
function list_key_that_may_hold_null_keeps_later_keys(array $values): array
{
    if (isset($values[1])) {
        return ['x'];
    }

    // @mago-expect analysis:invalid-return-statement
    return $values;
}
