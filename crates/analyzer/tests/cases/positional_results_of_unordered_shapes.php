<?php

declare(strict_types=1);

/** @param 'b' $value */
function positional_takes_b(string $value): void {}

/** @param 'a' $value */
function positional_takes_a(string $value): void {}

function positional_results_of_unordered_shapes(): void
{
    $keys = array_keys(['b' => 1, 'a' => 'x']);
    positional_takes_a($keys[0]); // @mago-expect analysis:possibly-invalid-argument
    positional_takes_b($keys[0]); // @mago-expect analysis:possibly-invalid-argument

    $single = array_keys(['b' => 1]);
    positional_takes_b($single[0]);

    $spread = [...[2 => 'a', 1 => 'b']];
    positional_takes_a($spread[0]); // @mago-expect analysis:possibly-invalid-argument
    positional_takes_b($spread[0]); // @mago-expect analysis:possibly-invalid-argument

    $list = [...['a', 'b']];
    positional_takes_a($list[0]);
    positional_takes_b($list[1]);
}
