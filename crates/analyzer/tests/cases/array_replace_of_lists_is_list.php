<?php

declare(strict_types=1);

/**
 * @param list<string> $base
 * @param list<string> $overrides
 *
 * @return list<string>
 */
function replace_items(array $base, array $overrides): array
{
    return array_replace($base, $overrides);
}

/**
 * @param non-empty-list<int> $base
 * @param list<string> $overrides
 *
 * @return non-empty-list<int|string>
 */
function replace_mixed(array $base, array $overrides): array
{
    return array_replace($base, $overrides);
}
