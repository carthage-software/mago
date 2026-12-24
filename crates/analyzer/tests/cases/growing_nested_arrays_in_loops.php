<?php

declare(strict_types=1);

/** @param int|list<mixed> $value */
function growing_nested_arrays_take(int|array $value): void {}

function growing_nested_arrays_in_loops(): void
{
    $nested = 0;
    while (rand(0, 1)) {
        $nested = [$nested];
        while (rand(0, 1)) {
            $nested = [$nested];
            while (rand(0, 1)) {
                $nested = [$nested];
            }
        }
    }

    growing_nested_arrays_take($nested);
}

/** @param list<array{id: int, name: string}> $users */
function growing_nested_arrays_keep_fixed_depth(array $users): void
{
    $tree = ['meta' => ['a' => ['b' => []]]];
    foreach ($users as $user) {
        $tree['meta']['a']['b'][] = $user['id'];
    }

    /** @param array{meta: array{a: array{b: list<int>}}} $value */
    $take = static function (array $value): void {};
    $take($tree);
}
