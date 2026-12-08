<?php

declare(strict_types=1);

class Handler {}

final class Sealed {}

/**
 * @param array{handler: int|callable} $left
 * @param array{handler: Handler|int} $right
 */
function shape_with_open_class(array $left, array $right): int
{
    if ($left === $right) {
        if (is_int($left['handler'])) {
            return 1;
        }

        return 2;
    }

    return 3;
}

/**
 * @param list{int|callable} $left
 * @param list{Handler|int} $right
 */
function list_with_open_class(array $left, array $right): int
{
    if ($left === $right) {
        if (is_int($left[0])) {
            return 1;
        }

        return 2;
    }

    return 3;
}

/**
 * @param array{handler: int|callable} $left
 * @param array{handler: Sealed|int} $right
 *
 * @return array{handler: int}
 */
function shape_with_final_class(array $left, array $right): array
{
    if ($left === $right) {
        return $left;
    }

    return ['handler' => 0];
}
