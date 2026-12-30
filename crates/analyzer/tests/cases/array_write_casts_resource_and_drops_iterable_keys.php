<?php

declare(strict_types=1);

/**
 * @return int|resource
 */
function array_write_casts_resource_key()
{
    return 1;
}

/**
 * @return int|iterable<string>
 */
function array_write_drops_iterable_key()
{
    return 1;
}

function array_write_casts_resource_and_drops_iterable_keys_take(int $_k): void {}

/**
 * @param array<0|1, int> $_a
 */
function array_write_casts_bool_key_take(array $_a): void {}

function array_write_casts_resource_and_drops_iterable_keys(bool $b): void
{
    $usage = [];
    // @mago-expect analysis:mismatched-array-index
    $usage[array_write_casts_resource_key()] = 1;
    foreach ($usage as $key => $_) {
        array_write_casts_resource_and_drops_iterable_keys_take($key);
    }

    $nested = ['items' => []];
    // @mago-expect analysis:mismatched-array-index
    $nested['items'][array_write_drops_iterable_key()]['qty'] = 1;
    foreach ($nested['items'] as $key => $_) {
        array_write_casts_resource_and_drops_iterable_keys_take($key);
    }

    $flags = [];
    // @mago-expect analysis:invalid-array-index
    $flags[$b] = 1;
    array_write_casts_bool_key_take($flags);
}
