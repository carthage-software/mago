<?php

declare(strict_types=1);

function array_map_pad_take_int(int $_value): void
{
}

/**
 * @param list<int> $numbers
 */
function array_map_pads_shorter_arrays_with_null(array $numbers): void
{
    array_map(static function ($left, $right): void {
        array_map_pad_take_int($left);
        // @mago-expect analysis:possibly-null-argument
        array_map_pad_take_int($right);
    }, [1, 2], [3]);

    array_map(static function ($left, $right): void {
        // @mago-expect analysis:possibly-null-argument
        array_map_pad_take_int($left);
        array_map_pad_take_int($right);
    }, [1], [3, 4]);

    array_map(static function ($left, $right): void {
        array_map_pad_take_int($left);
        array_map_pad_take_int($right);
    }, [1, 2], [3, 4]);

    array_map(static function ($left, $right): void {
        array_map_pad_take_int($left);
        array_map_pad_take_int($right);
    }, $numbers, [3, 4]);
}
