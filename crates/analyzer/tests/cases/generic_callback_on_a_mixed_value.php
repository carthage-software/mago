<?php

declare(strict_types=1);

/**
 * @template TKey of array-key
 *
 * @param string|array<TKey, string> $data
 *
 * @return ($data is string ? string : array<TKey, string>)
 */
function escape_each(string|array $data): string|array
{
    return $data;
}

/** @param array{ids: mixed} $vars */
function escape_mixed(array $vars): array
{
    // @mago-expect analysis:mixed-argument
    return array_map('escape_each', $vars['ids']);
}

/** @param array{ids: mixed} $vars */
function escape_mixed_through_a_closure(array $vars): array
{
    // @mago-expect analysis:mixed-argument
    return array_map(escape_each(...), $vars['ids']);
}
