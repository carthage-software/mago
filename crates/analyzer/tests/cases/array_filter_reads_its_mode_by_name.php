<?php

declare(strict_types=1);

/**
 * @return callable(int): bool
 */
function array_filter_reads_its_mode_by_name_value_callback(): callable
{
    return static fn(int $value): bool => $value > 0;
}

/**
 * @param array<string, int> $map
 *
 * @return array<string, int>
 */
function array_filter_reads_its_mode_by_name(array $map): array
{
    return array_filter(
        array: $map,
        mode: ARRAY_FILTER_USE_KEY,
        // @mago-expect analysis:invalid-argument
        callback: array_filter_reads_its_mode_by_name_value_callback(),
    );
}

/**
 * @param array<string, int> $map
 *
 * @return array<string, int>
 */
function array_filter_reads_its_mode_by_position(array $map): array
{
    // @mago-expect analysis:invalid-argument
    return array_filter($map, array_filter_reads_its_mode_by_name_value_callback(), ARRAY_FILTER_USE_KEY);
}
