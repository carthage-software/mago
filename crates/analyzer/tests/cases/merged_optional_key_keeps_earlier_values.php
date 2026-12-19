<?php

declare(strict_types=1);

/**
 * @param array{total?: int|string, ...<string, int>} $merged
 */
function merged_optional_key_takes_either(array $merged): void
{
    echo count($merged);
}

/**
 * @param array{total?: string, ...<string, int>} $merged
 */
function merged_optional_key_takes_string(array $merged): void
{
    echo count($merged);
}

/**
 * @param array<string, int> $counts
 * @param array{total?: string} $options
 */
function merged_optional_key_keeps_earlier_values(array $counts, array $options): void
{
    merged_optional_key_takes_either(array_merge($counts, $options));
    merged_optional_key_takes_either([...$counts, ...$options]);

    merged_optional_key_takes_string(array_merge($counts, $options)); // @mago-expect analysis:possibly-invalid-argument
    merged_optional_key_takes_string([...$counts, ...$options]); // @mago-expect analysis:possibly-invalid-argument
}

/**
 * @param array<'a'|'b', int> $counts
 * @param array{total?: string} $options
 */
function merged_optional_key_ignores_other_keys(array $counts, array $options): void
{
    merged_optional_key_takes_string(array_merge($counts, $options));
}
