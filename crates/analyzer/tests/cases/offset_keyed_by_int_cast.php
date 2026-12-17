<?php

declare(strict_types=1);

/**
 * @param array{0?: int, 1?: int} $values
 */
function offset_cast_isset(array $values, bool $flag): int
{
    return isset($values[(int) $flag]) ? $values[(int) $flag] : 1;
}

/**
 * @param array<int, int> $values
 *
 * @return 123
 */
function offset_cast_assigned(array $values, bool $flag): int
{
    $values[(int) $flag] = 123;

    return $values[(int) $flag];
}

/**
 * @param array<int, int> $values
 *
 * @return 123
 */
function offset_cast_key_changes(array $values, bool $flag): int
{
    $values[(int) $flag] = 123;
    $flag = !$flag;

    // @mago-expect analysis:invalid-return-statement
    return $values[(int) $flag];
}
