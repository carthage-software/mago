<?php

declare(strict_types=1);

/**
 * @param list<string> $expected
 */
function renumber_expects_list(array $expected): string
{
    return implode(',', $expected);
}

/**
 * @param list<string> $list
 * @param array<int, string> $ints
 */
function renumber_int_keys(array $list, array $ints): void
{
    $spliced = $list;
    array_splice($spliced, 0, 0, ['k' => 'z']);
    renumber_expects_list($spliced);

    $unshifted = $ints;
    array_unshift($unshifted, 'x');
    renumber_expects_list($unshifted);

    $shifted = $ints;
    array_shift($shifted);
    renumber_expects_list($shifted);
}
