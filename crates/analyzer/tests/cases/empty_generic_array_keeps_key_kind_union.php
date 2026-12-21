<?php

declare(strict_types=1);

/**
 * @param array<int, string>|array<string, int> $_data
 */
function empty_generic_array_take_union(array $_data): void
{
}

/**
 * @param array<int, string>|array<string, int> $param
 * @param array<never, never> $empty
 */
function empty_generic_array_keeps_key_kind_union(array $param, array $empty, bool $flag): void
{
    empty_generic_array_take_union($flag ? $param : $empty);
}
