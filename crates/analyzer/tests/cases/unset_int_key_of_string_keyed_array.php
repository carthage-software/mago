<?php

declare(strict_types=1);

/**
 * @param list<string> $names
 *
 * @return array<string, int>
 */
function unset_int_keys_of_flipped(array $names, int $index): array
{
    $keys = array_flip($names);
    unset($keys[3]);
    unset($keys[$index]);

    return $keys;
}

/**
 * @param array<non-decimal-int-string, int> $counts
 * @param list<string> $names
 */
function unset_keys_that_cannot_exist(array $counts, array $names): int
{
    unset($counts[3]); // @mago-expect analysis:mismatched-array-index
    unset($names['x']); // @mago-expect analysis:mismatched-array-index

    return count($counts) + count($names);
}
