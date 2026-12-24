<?php

declare(strict_types=1);

/**
 * @param list{object} $objects
 */
function unpacked_argument_take_objects(array $objects): int
{
    return count($objects);
}

/**
 * @param list{string} $strings
 */
function unpacked_argument_take_strings(array $strings): int
{
    return count($strings);
}

/**
 * @param list{object} $objects
 * @param list{string} $strings
 */
function unpacked_argument_check_says_nothing_of_the_array(array $objects, array $strings): int
{
    $count = 0;
    if (get_class(...$objects) === Exception::class) {
        $count += unpacked_argument_take_objects($objects);
    }

    if (gettype(...$strings) === 'string') {
        $count += unpacked_argument_take_strings($strings);
    }

    return $count;
}
