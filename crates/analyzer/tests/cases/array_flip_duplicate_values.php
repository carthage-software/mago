<?php

declare(strict_types=1);

/** @param 'a' $value */
function array_flip_takes_a(string $value): void {}

/** @param 2 $value */
function array_flip_takes_two(int $value): void {}

/** @param 0|1 $value */
function array_flip_takes_bit(int $value): void {}

/** @param list{0: 'x', 1?: 'x'} $maybe */
function array_flip_duplicate_values(array $maybe): void
{
    $keyed = array_flip(['b' => 'x', 'a' => 'x']);
    array_flip_takes_a($keyed['x']); // @mago-expect analysis:possibly-invalid-argument

    $list = array_flip(['x', 'y', 'x']);
    array_flip_takes_two($list['x']);

    $optional = array_flip($maybe);
    array_flip_takes_bit($optional['x']);
}
